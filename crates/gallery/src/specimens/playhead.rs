use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};
use totemui::{Playhead, PlayheadOm, PlayheadTreatment, Theme};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(PlayheadTreatment {
    Checker,
    Solid,
    Overlay
});

pub struct PlayheadSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    treatment: PlayheadTreatment,
}

impl Specimen for PlayheadSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Now"], &shared, cx).starts_with(&["Now"], cx),
            shared,
            treatment: PlayheadTreatment::Checker,
        }
    }
}

impl Render for PlayheadSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let width = match self.treatment {
            PlayheadTreatment::Overlay => 56.0,
            _ => 144.0,
        };
        let at = self.shared.read(cx).playhead as f32 / 60.0 * 180.0;
        let playhead = Playhead::new()
            .treatment(self.treatment)
            .om(PlayheadOm::new().now(self.menu.read(cx).on("Now")));
        let choose = cx.listener(|specimen, treatment: &PlayheadTreatment, _, cx| {
            specimen.treatment = *treatment;
            cx.notify();
        });
        stack()
            .child(choices("Style", self.treatment, choose))
            .child(self.menu.clone())
            .child(
                div()
                    .relative()
                    .w(px(180.0))
                    .min_h(px(64.0))
                    .child(div().w(px(180.0)).h(px(8.0)).bg(theme.line))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left(px((at - width / 2.0).round()))
                            .child(playhead),
                    ),
            )
    }
}
