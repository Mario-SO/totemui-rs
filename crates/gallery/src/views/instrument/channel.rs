use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};
use totemui::{
    Callout, CalloutAccent, FrequencyTag, FrequencyTagState, Status, StatusFooter, StatusOm,
    Treatment,
};

use super::data::parameters;

/// The frequencies in reach and what comes in on one, beside the parameters it is tuned with.
#[derive(IntoElement)]
pub struct Channel {
    pub treatment: Treatment,
}

impl RenderOnce for Channel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tag = |frequency, state| FrequencyTag::new(frequency).state(state);
        let status = Status::new(parameters())
            .treatment(self.treatment)
            .om(StatusOm::new().footer(StatusFooter::new(122, 49)));
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(36.0))
            .w(px(296.0))
            .h(px(112.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .w(px(73.0))
                    .gap(px(3.0))
                    .child(tag("134.95", FrequencyTagState::Idle))
                    .child(tag("130.02", FrequencyTagState::Selected))
                    .child(tag("120.10", FrequencyTagState::Live))
                    .child(
                        Callout::new("SIG 35", "SNR -7")
                            .third("DUR 6.9s")
                            .accent(CalloutAccent::Signal),
                    ),
            )
            .child(status)
    }
}
