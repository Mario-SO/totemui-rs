use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};
use totemui::{EventLanes, EventLanesOm, TimeAxis};

use super::data::tracks;

/// The seconds in view, where they start, and how many have passed.
const SPAN: f64 = 30.0;
const START: f64 = -7.8;
const ELAPSED: f64 = 12.0;

/// Events of the last seconds over a time axis.
#[derive(IntoElement)]
pub struct Scanner;

impl RenderOnce for Scanner {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let lanes = EventLanes::new(tracks(), (START, START + SPAN))
            .om(EventLanesOm::new().playhead(ELAPSED));
        div()
            .flex()
            .flex_col()
            .w(px(200.0))
            .child(lanes)
            .child(TimeAxis::new(ELAPSED, SPAN).length(200.0))
    }
}
