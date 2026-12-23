use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Callout, CalloutAccent, CalloutOm};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, setting, stack};
use crate::shared::Shared;

named!(CalloutAccent {
    Neutral,
    Signal,
    Secondary
});

pub struct CalloutSpecimen {
    menu: Entity<Menu>,
    accent: CalloutAccent,
    third: bool,
}

impl Specimen for CalloutSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Third"], &shared, cx).starts_with(&["Third"], cx),
            accent: CalloutAccent::Neutral,
            third: true,
        }
    }
}

impl Render for CalloutSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let third = self.third && self.menu.read(cx).on("Third");
        let callout = Callout::new("SIG 35", "SNR -7")
            .third("DUR 6.9s")
            .accent(self.accent)
            .om(CalloutOm::new().third(third));
        let choose = cx.listener(|specimen, accent: &CalloutAccent, _, cx| {
            specimen.accent = *accent;
            cx.notify();
        });
        let show = cx.listener(|specimen, third: &bool, _, cx| {
            specimen.third = *third;
            cx.notify();
        });
        stack()
            .child(choices("Accent", self.accent, choose))
            .child(setting("line", "THIRD", self.third, show))
            .child(self.menu.clone())
            .child(callout)
    }
}
