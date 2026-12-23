use std::rc::Rc;

use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Waveform, prelude::*};

use super::Specimen;
use crate::chrome::{choices, named, stack};
use crate::shared::Shared;

#[derive(Clone, Copy, PartialEq)]
enum Range {
    Whole,
    Selected,
}

named!(Range { Whole, Selected });

/// Four hits, the last two softer.
fn clip() -> Rc<[f32]> {
    let sample = |index: u16| {
        let decay = (-f32::from(index % 1500) / 420.0).exp();
        let level = if index < 3000 { 0.9 } else { 0.6 };
        (f32::from(index) * 0.9).sin() * decay * level
    };
    (0..6000).map(sample).collect()
}

pub struct WaveformSpecimen {
    shared: Entity<Shared>,
    clip: Rc<[f32]>,
    range: Range,
}

impl Specimen for WaveformSpecimen {
    fn new(shared: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            shared,
            clip: clip(),
            range: Range::Whole,
        }
    }
}

impl Render for WaveformSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shared = self.shared.read(cx);
        let selection = (self.range == Range::Selected).then_some(shared.range);
        let clip = Waveform::new(self.clip.clone())
            .duration(60)
            .position(shared.playhead)
            .selection(selection)
            .id("clip");
        let choose = cx.listener(|specimen, range: &Range, _, cx| {
            specimen.range = *range;
            cx.notify();
        });
        stack()
            .child(choices("Range", self.range, choose))
            .child(clip)
    }
}
