use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Face, FaceKey, FaceKeys, FaceKeysLayout};

use super::Specimen;
use crate::chrome::{choices, named, stack};
use crate::shared::Shared;

named!(FaceKeysLayout {
    Legend,
    Keys,
    Inline
});

/// The keys on the front of the instrument.
pub fn keys() -> FaceKeys {
    FaceKeys::new([
        FaceKey::new("J", "CONFIRM", Face::Blue),
        FaceKey::new("I", "LIVE", Face::Green),
        FaceKey::new("L", "EJECT", Face::Red),
        FaceKey::new("K", "PIN", Face::Pink),
    ])
}

pub struct FaceKeysSpecimen {
    layout: FaceKeysLayout,
}

impl Specimen for FaceKeysSpecimen {
    fn new(_: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            layout: FaceKeysLayout::Legend,
        }
    }
}

impl Render for FaceKeysSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose = cx.listener(|specimen, layout: &FaceKeysLayout, _, cx| {
            specimen.layout = *layout;
            cx.notify();
        });
        // Wide enough for the actions to fit on one line.
        let keys = keys().layout(self.layout).title("TOTEMUI").width(284.0);
        stack()
            .child(choices("Style", self.layout, choose))
            .child(keys)
    }
}
