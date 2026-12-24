use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, px};
use totemui::{Fader, FaderOm, Label, Layer, ParallaxContext, Part, Tone, Value, ValueOm};

use super::Specimen;
use super::parallax_context::Input;
use crate::chrome::{choices, named, note, open_trial, stack};
use crate::shared::Shared;

#[derive(Clone, Copy)]
enum Depth {
    Back = -1,
    Flat = 0,
    Front = 1,
}

named!(Depth { Back, Flat, Front });

#[derive(Clone, Copy)]
enum Role {
    Decorative,
    Interactive,
}

named!(Role {
    Decorative,
    Interactive
});

pub struct LayerSpecimen {
    shared: Entity<Shared>,
    depth: Depth,
    role: Role,
}

impl Specimen for LayerSpecimen {
    fn new(shared: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            shared,
            depth: Depth::Front,
            role: Role::Interactive,
        }
    }
}

impl Render for LayerSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose_depth = cx.listener(|specimen, depth: &Depth, _, cx| {
            specimen.depth = *depth;
            cx.notify();
        });
        let choose_role = cx.listener(|specimen, role: &Role, _, cx| {
            specimen.role = *role;
            cx.notify();
        });
        let depth = f64::from(self.depth as i32);
        let layer = match self.role {
            Role::Interactive => {
                let percent = |value: Value| value.om(ValueOm::new().unit("%"));
                let fader = Fader::new("gain", "Helper layer gain", 70).om(FaderOm::new()
                    .label(Part::with(|_| Label::new("GAIN")))
                    .value(Part::with(percent)));
                Layer::new(depth, fader).interactive(true)
            }
            Role::Decorative => Layer::new(depth, Label::new("MARK").tone(Tone::Pink)),
        };
        let field = ParallaxContext::new("field", &self.shared.read(cx).clock)
            .input(Input::Pointer.into())
            .w(px(220.0))
            .h(px(88.0))
            .p(px(10.0))
            .child(layer);
        stack()
            .child(choices("Depth", self.depth, choose_depth))
            .child(choices("Role", self.role, choose_role))
            .child(field)
            .child(note(
                "Decorative layers ignore the pointer. Interactive layers keep the wrapped fader usable.",
            ))
            .child(open_trial(&self.shared, cx))
    }
}
