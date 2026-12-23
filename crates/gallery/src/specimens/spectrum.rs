use std::rc::Rc;

use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Curve, Interval, Part, Scale, Spectrum, SpectrumOm};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(Curve { Linear, Log });

/// Sixteen spectra, newest first. One of the three tones in them drifts.
fn spectra(gain: f64) -> Vec<Rc<[f64]>> {
    let spectrum = |age: u8| {
        let age = f64::from(age);
        let level = |index: u8| {
            let index = f64::from(index);
            let near = |at: f64, width: f64| (-((index - at) / width).powi(2)).exp();
            let tones =
                near(22.0, 3.0) + 0.7 * near(48.0 + age / 3.0, 2.0) + 0.35 * near(66.0, 5.0);
            gain * (0.12 + tones) * (0.8 + 0.2 * (index * 2.3 + age * 1.7).sin())
        };
        (0..80).map(level).collect()
    };
    (0..16).map(spectrum).collect()
}

fn hertz(value: f64) -> String {
    if value < 1000.0 {
        value.to_string()
    } else {
        format!("{}K", (value / 1000.0).round())
    }
}

pub struct SpectrumSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    curve: Curve,
}

impl Specimen for SpectrumSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Peaks", "Axis", "Waterfall", "Band", "Cursor"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            shared,
            curve: Curve::Linear,
        }
    }
}

impl Render for SpectrumSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spectra = spectra(self.shared.read(cx).gain);
        let newest = spectra[0].clone();
        let peaks = || {
            let highest = |index| spectra.iter().map(|row| row[index]).fold(0.0, f64::max);
            (0..newest.len()).map(highest).collect::<Vec<f64>>()
        };
        let menu = self.menu.read(cx);
        let axis = menu.on("Axis");
        let om = SpectrumOm::new()
            .peaks(menu.on("Peaks").then(peaks))
            .axis(axis.then(|| Part::with(|axis: Scale| axis.format(hertz))))
            .waterfall(spectra.iter().filter(|_| menu.on("Waterfall")).cloned());
        let spectrum = Spectrum::new(newest.clone())
            .span((20.0, 20_000.0))
            .curve(self.curve)
            .width(200.0)
            .band(menu.on("Band").then_some(Interval::new(4000.0, 8000.0)))
            .cursor(menu.on("Cursor").then_some(5600.0))
            .om(om);
        let choose = cx.listener(|specimen, curve: &Curve, _, cx| {
            specimen.curve = *curve;
            cx.notify();
        });
        stack()
            .child(choices("Curve", self.curve, choose))
            .child(self.menu.clone())
            .child(spectrum)
    }
}
