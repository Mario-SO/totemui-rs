use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};
use totemui::{
    Label, Layer, ParallaxContext, ParallaxInput, Point, Theme, Tone, Treatment, Value, ValueOm,
};

use super::Specimen;
use crate::chrome::{choices, named, note, open_trial, setting, stack};
use crate::shared::Shared;

#[derive(Clone, Copy)]
pub enum Input {
    Pointer,
    Manual,
}

named!(Input { Pointer, Manual });

impl From<Input> for ParallaxInput {
    fn from(input: Input) -> Self {
        match input {
            Input::Pointer => Self::Pointer,
            Input::Manual => Self::Manual(Point::new(0.6, -0.4)),
        }
    }
}

#[derive(Clone, Copy)]
enum Motion {
    On,
    Off,
}

named!(Motion { On, Off });

pub struct ParallaxContextSpecimen {
    shared: Entity<Shared>,
    input: Input,
    motion: Motion,
    disabled: bool,
}

impl Specimen for ParallaxContextSpecimen {
    fn new(shared: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            shared,
            input: Input::Pointer,
            motion: Motion::On,
            disabled: false,
        }
    }
}

impl Render for ParallaxContextSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let choose_input = cx.listener(|specimen, input: &Input, _, cx| {
            specimen.input = *input;
            cx.notify();
        });
        let choose_motion = cx.listener(|specimen, motion: &Motion, _, cx| {
            specimen.motion = *motion;
            cx.notify();
        });
        let disable = cx.listener(|specimen, disabled: &bool, _, cx| {
            specimen.disabled = *disabled;
            cx.notify();
        });

        let line = theme.line.opacity(0.4);
        let rule = |at: usize| px(at as f32 * 12.0);
        let backdrop = div()
            .size_full()
            .overflow_hidden()
            .border(px(1.0))
            .border_color(line)
            .children((0..19).map(|column| {
                let rule = div().absolute().top_0().left(rule(column));
                rule.w(px(1.0)).h_full().bg(line)
            }))
            .children((0..8).map(|row| {
                let rule = div().absolute().left_0().top(rule(row));
                rule.h(px(1.0)).w_full().bg(line)
            }));
        let corner = || div().absolute().size(px(7.0)).border_color(theme.pink);
        let marks = div()
            .size_full()
            .child(
                corner()
                    .top_0()
                    .left_0()
                    .border_t(px(1.0))
                    .border_l(px(1.0)),
            )
            .child(
                corner()
                    .top_0()
                    .right_0()
                    .border_t(px(1.0))
                    .border_r(px(1.0)),
            )
            .child(
                corner()
                    .bottom_0()
                    .left_0()
                    .border_b(px(1.0))
                    .border_l(px(1.0)),
            )
            .child(
                corner()
                    .bottom_0()
                    .right_0()
                    .border_b(px(1.0))
                    .border_r(px(1.0)),
            );
        let shared = self.shared.read(cx);
        let gain = Value::new(shared.gain)
            .treatment(Treatment::Plain)
            .om(ValueOm::new().unit("%"));
        let field = ParallaxContext::new("field", &shared.clock)
            .disabled(self.disabled || matches!(self.motion, Motion::Off))
            .input(self.input.into())
            .w(px(220.0))
            .h(px(88.0))
            .child(div().absolute().inset_0().child(Layer::new(-1.0, backdrop)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(4.0))
                    .p(px(10.0))
                    .child(Label::new("FIXED").tone(Tone::Muted))
                    .child(gain),
            )
            .child(div().absolute().inset_0().child(Layer::new(1.0, marks)));
        stack()
            .child(choices("Input", self.input, choose_input))
            .child(choices("Motion", self.motion, choose_motion))
            .child(setting("disabled", "DISABLED", self.disabled, disable))
            .child(field)
            .child(note(
                "Hover the field. Unwrapped children stay put. Decorative layers shift by whole pixels.",
            ))
            .child(open_trial(&self.shared, cx))
    }
}
