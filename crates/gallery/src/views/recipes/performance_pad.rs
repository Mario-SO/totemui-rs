use gpui::{Context, IntoElement, Render, Window};
use totemui::{
    Binding, Face, Label, Supplied, Tone, TriggerPad, TriggerPadHit, TriggerPadOm,
    TriggerPadRelease,
};

/// A pad that remembers how it was last hit.
pub struct PerformancePad {
    /// `None` when the device does not measure it.
    pressure: Option<f64>,
    hold: f64,
    /// The pressure of the hit that is still down.
    pending: Option<f64>,
}

impl PerformancePad {
    pub fn new() -> Self {
        Self {
            pressure: Some(0.7),
            hold: 0.4,
            pending: None,
        }
    }
}

impl Render for PerformancePad {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pressure = self.pressure.map_or_else(
            || Supplied::custom(|_, _, _| Label::new("LAST PRESSURE —").tone(Tone::Muted)),
            Supplied::from,
        );
        let om = TriggerPadOm::new()
            .binding(Binding::key("K").face(Face::Green))
            .pressure(pressure)
            .hold(self.hold)
            .repeat(4.0);
        TriggerPad::new("hit", "HIT")
            .shortcut("K")
            .on_hit(cx.listener(|pad, hit: &TriggerPadHit, _, _| pad.pending = hit.pressure))
            .on_release(cx.listener(|pad, release: &TriggerPadRelease, _, cx| {
                if !release.cancelled {
                    pad.pressure = pad.pending;
                    pad.hold = release.held;
                    cx.notify();
                }
            }))
            .om(om)
    }
}
