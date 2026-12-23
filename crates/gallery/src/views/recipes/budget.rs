use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};
use totemui::{Counter, CounterOm, Meter, MeterOm, prelude::*};

/// The share of a budget at which it is nearly spent.
const WARNING: f64 = 0.85;

/// How much of a budget is spent, in figures and on a meter.
#[derive(IntoElement)]
pub struct Budget {
    id: &'static str,
    used: f64,
    total: f64,
}

impl Budget {
    pub fn new(id: &'static str, used: f64, total: f64) -> Self {
        Self { id, used, total }
    }
}

impl RenderOnce for Budget {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { id, used, total } = self;
        // Nothing can be a share of nothing.
        let meter = (total > 0.0).then(|| {
            Meter::new(100.0 * used / total)
                .id(id)
                .aria_label("Budget used")
                .om(MeterOm::new().threshold(100.0 * WARNING))
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.0))
            .child(Counter::new(used, total).om(CounterOm::new().remaining(true)))
            .children(meter)
    }
}
