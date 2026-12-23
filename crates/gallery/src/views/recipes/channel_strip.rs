use std::rc::Rc;

use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};
use totemui::{
    Fader, FaderOm, Label, Layer, Meter, MeterOm, Part, Sparkline, SparklineOm, Switch, SwitchOm,
    Tone, Treatment, Value, ValueOm, prelude::*,
};

type Handler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// How far each part shifts inside a `ParallaxContext`.
#[derive(Clone, Copy, Default)]
pub struct Depths {
    pub gain: f64,
    pub history: f64,
    pub monitor: f64,
    pub level: f64,
}

/// The gain of a channel and where it has been, beside its monitor switch and output level.
#[derive(IntoElement)]
pub struct ChannelStrip {
    gain: f64,
    samples: Rc<[f64]>,
    monitor: bool,
    output: f64,
    name: &'static str,
    monitor_label: &'static str,
    depths: Depths,
    on_gain_change: Option<Handler<f64>>,
    on_monitor_change: Option<Handler<bool>>,
}

impl ChannelStrip {
    /// A strip whose gain is the last of `samples`.
    pub fn new(samples: Rc<[f64]>, monitor: bool, output: f64) -> Self {
        Self {
            gain: samples.last().copied().unwrap_or_default(),
            samples,
            monitor,
            output,
            name: "Channel",
            monitor_label: "MONITOR",
            depths: Depths::default(),
            on_gain_change: None,
            on_monitor_change: None,
        }
    }

    pub fn on_gain_change(
        mut self,
        on_change: impl Fn(&f64, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_gain_change = Some(Rc::new(on_change));
        self
    }

    pub fn on_monitor_change(
        mut self,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_monitor_change = Some(Rc::new(on_change));
        self
    }

    /// Give each part a layer of its own, and tell the strip apart from others by name.
    pub fn layered(mut self, depths: Depths) -> Self {
        self.depths = depths;
        self.name = "Interactive channel";
        self.monitor_label = "INTERACTIVE MONITOR";
        self
    }
}

impl RenderOnce for ChannelStrip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { name, depths, .. } = self;
        let column = || div().flex().flex_col().items_start();
        let label = |text: SharedString| Label::new(text).tracking(1.0);
        let layer = |depth, part: gpui::AnyElement| Layer::new(depth, part).interactive(true);

        let percent = |value: Value| value.om(ValueOm::new().unit("%"));
        let mut gain = Fader::new("gain", format!("{name} gain"), self.gain).om(FaderOm::new()
            .label(Part::with(move |_| label("GAIN".into())))
            .value(Part::with(percent))
            .scale(true));
        if let Some(on_change) = self.on_gain_change {
            gain = gain.on_change(move |gain, window, cx| on_change(gain, window, cx));
        }
        let history = Sparkline::new(self.samples).om(SparklineOm::new().latest(false));

        let mut monitor =
            Switch::new("monitor", self.monitor_label, self.monitor).om(SwitchOm::new()
                .label(Part::with(|label: Label| label.tracking(1.0)))
                .state(true));
        if let Some(on_change) = self.on_monitor_change {
            monitor = monitor.on_change(move |on, window, cx| on_change(on, window, cx));
        }
        let meter = Meter::new(self.output)
            .id("level")
            .aria_label(format!("{name} output"))
            .om(MeterOm::new().scale(false).peak(90.0));
        let reading = percent(Value::new(self.output)).treatment(Treatment::Plain);
        let level = column()
            .gap(px(4.0))
            .child(label("OUTPUT".into()).tone(Tone::Muted))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(4.0))
                    .child(meter)
                    .child(div().mt(px(6.0)).child(reading)),
            );

        div()
            .flex()
            .items_start()
            .gap(px(32.0))
            .child(
                column()
                    .gap(px(8.0))
                    .child(layer(depths.gain, gain.into_any_element()))
                    .child(layer(depths.history, history.into_any_element())),
            )
            .child(
                column()
                    .gap(px(24.0))
                    .child(layer(depths.monitor, monitor.into_any_element()))
                    .child(layer(depths.level, level.into_any_element())),
            )
    }
}
