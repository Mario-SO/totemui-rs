use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Controls, ControlsLayout};

use super::Specimen;
use crate::chrome::{choices, motion_picker, named, stack};
use crate::shared::Shared;

named!(ControlsLayout { Panel, Inline });

pub struct ControlsSpecimen {
    shared: Entity<Shared>,
    layout: ControlsLayout,
}

impl Specimen for ControlsSpecimen {
    fn new(shared: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            shared,
            layout: ControlsLayout::Panel,
        }
    }
}

impl Render for ControlsSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clock = &self.shared.read(cx).clock;
        let fps = clock.fps(cx);
        let picker = motion_picker("fps", "Motion FPS", clock, cx);
        let motion = format!("{} FPS", fps.hz());
        let variants = match self.layout {
            ControlsLayout::Panel => "PX 4",
            ControlsLayout::Inline => "PX 5",
        };
        let controls = Controls::new("GLACIER", motion, variants)
            .motion_control(picker)
            .layout(self.layout);
        let choose = cx.listener(|specimen, layout: &ControlsLayout, _, cx| {
            specimen.layout = *layout;
            cx.notify();
        });
        stack()
            .child(choices("Layout", self.layout, choose))
            .child(controls)
    }
}
