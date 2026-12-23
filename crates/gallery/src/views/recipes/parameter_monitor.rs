use std::rc::Rc;

use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};
use totemui::{Delta, Label, Plot, Sparkline, SparklineOm, Tone, Value, ValueOm};

/// A parameter, how far it is from where it started, and where it has been.
#[derive(IntoElement)]
pub struct ParameterMonitor {
    label: &'static str,
    baseline: f64,
    samples: Rc<[f64]>,
    window: Option<u32>,
}

impl ParameterMonitor {
    pub fn new(label: &'static str, baseline: f64, samples: Rc<[f64]>) -> Self {
        Self {
            label,
            baseline,
            samples,
            window: None,
        }
    }

    /// Say how many seconds the samples cover.
    pub fn window(mut self, seconds: Option<u32>) -> Self {
        self.window = seconds;
        self
    }
}

impl RenderOnce for ParameterMonitor {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let current = self.samples.last().copied();
        let om = SparklineOm::new()
            .latest(false)
            .extrema(true)
            .window(self.window.map(|seconds| format!("{seconds}s")));
        let label = Label::new(self.label).tone(Tone::Muted).tracking(1.0);
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(4.0))
                    .child(label)
                    .children(current.map(|now| Value::new(now).om(ValueOm::new().unit("%"))))
                    .children(current.map(|now| {
                        let delta = Delta::new(self.baseline, now);
                        div().mt(px(1.0)).ml(px(12.0)).child(delta)
                    })),
            )
            .child(Sparkline::new(self.samples).plot(Plot::Filled).om(om))
    }
}
