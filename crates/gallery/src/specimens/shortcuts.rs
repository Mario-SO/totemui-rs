use gpui::{
    Context, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Role,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use totemui::{Binding, Bindings, Face, StateLamp, StateLampOm, Theme, Treatment, Value};

use super::Specimen;
use crate::chrome::{note, stack};
use crate::shared::Shared;

const CHORDS: [(&str, &[&str], Face); 3] = [
    ("1", &["1"], Face::Blue),
    ("2", &["2"], Face::Green),
    ("Shift+Digit3", &["SHIFT", "3"], Face::Pink),
];

pub struct ShortcutsSpecimen {
    field: FocusHandle,
    counts: [u32; CHORDS.len()],
    last: Option<usize>,
}

impl Specimen for ShortcutsSpecimen {
    fn new(_: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            field: cx.focus_handle().tab_stop(true),
            counts: [0; CHORDS.len()],
            last: None,
        }
    }
}

impl Render for ShortcutsSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let mut bindings = Bindings::new("shortcuts").w_full();
        for (index, (chord, _, _)) in CHORDS.into_iter().enumerate() {
            let press = cx.listener(move |specimen, _, _, cx| {
                specimen.counts[index] += 1;
                specimen.last = Some(index);
                cx.notify();
            });
            bindings = bindings.on(chord, press);
        }
        let keys = CHORDS.iter().enumerate().map(|(index, (_, keys, face))| {
            let binding = if keys.len() > 1 {
                Binding::chord(keys.iter().copied())
            } else {
                Binding::key(keys[0])
            };
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(StateLamp::new(self.last == Some(index)).om(StateLampOm::none()))
                .child(binding.face(*face))
                .child(Value::new(self.counts[index]).treatment(Treatment::Plain))
        });
        let field = div()
            .id("field")
            .role(Role::Group)
            .aria_label("Shortcuts")
            .track_focus(&self.field)
            .flex()
            .flex_wrap()
            .gap_x(px(16.0))
            .gap_y(px(6.0))
            .p(px(12.0))
            .border(px(1.0))
            .border_color(theme.line)
            .focus(|field| field.border_color(theme.blue))
            .children(keys);
        stack().child(bindings.child(field)).child(note(
            "Click the field first. Its keys work only while it holds focus.",
            cx,
        ))
    }
}
