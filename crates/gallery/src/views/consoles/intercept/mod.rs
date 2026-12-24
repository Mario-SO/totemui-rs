//! 01: a receiver that listens in on a crowded band.

use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use totemui::{
    Binding, Channel, Chip, Clock, Counter, DataTag, DataTagState, Delta, DeltaOm, Encoder,
    EncoderOm, EventLanes, EventLanesOm, Face, FaceKey, FaceKeys, Fader, FaderOm, FrequencyTag,
    FrequencyTagState, Header, HeaderOm, HeaderReadouts, Interval, Label, LampState, LanePlayhead,
    LaneTrack, Live, LiveState, Log, LogEntry, Meter, MeterFill, MeterOm, Orientation, Part,
    PlayheadOm, Plot, RangeSelector, RangeSelectorOm, Scale, Scope, ScopeBlip, ScopeOm, Selector,
    SelectorOption, Sparkline, SparklineOm, Spectrum, SpectrumOm, StateLamp, StateLampOm, Status,
    Switch, SwitchOm, TextInput, TextInputOm, Theme, Time, TimeOm, Tone, Treatment, TriggerPad,
    TriggerPadOm, Value, prelude::*,
};

use super::motion::Motion;
use super::{column, console, deck, edit, inside, is_wide, panel, row};

mod receiver;

use receiver::{BINS, Lane, Mode, Receiver, SPAN};

/// The width of the plots.
const PLOT: f32 = 384.0;
const PADS: [&str; 4] = ["CAPTURE", "DECODE", "INJECT", "REPLAY"];
const MEMORIES: [&str; 3] = ["433.92", "434.15", "435.05"];

fn keys() -> [FaceKey; 4] {
    [
        FaceKey::new("Q", "CAPT", Face::Red),
        FaceKey::new("W", "DEC", Face::Green),
        FaceKey::new("E", "INJ", Face::Pink),
        FaceKey::new("R", "RPL", Face::Blue),
    ]
}

pub struct Intercept {
    receiver: Receiver,
    /// What is typed, but not sent.
    command: SharedString,
    clock: Clock,
    motion: Motion,
    focus: FocusHandle,
}

impl Intercept {
    pub fn new(clock: &Clock, cx: &mut Context<Self>) -> Self {
        Self {
            receiver: Receiver::default(),
            command: SharedString::default(),
            clock: clock.clone(),
            motion: Motion::new(Channel::Motion, clock),
            focus: cx.focus_handle(),
        }
    }

    fn hit(&mut self, index: usize, _: &mut Context<Self>) {
        match index {
            0 => self.receiver.capture(),
            1 => self.receiver.decode(),
            2 => self.receiver.inject(),
            _ => self.receiver.replay(),
        }
    }

    fn submit(&mut self) {
        self.receiver.run(&self.command);
        if !self.command.trim().is_empty() {
            self.command = SharedString::default();
        }
    }

    /// Buttons that go back to a frequency.
    fn memories(&self, cx: &mut Context<Self>) -> [impl IntoElement + use<>; 3] {
        let lock = self.receiver.lock;
        let blue = Theme::of(cx).blue;
        MEMORIES.map(|memory| {
            div()
                .id(memory)
                .role(Role::Button)
                .aria_label(format!("Tune {memory}"))
                .child(FrequencyTag::new(memory).state(FrequencyTagState::Idle))
                .when(lock, |button| button.opacity(0.5))
                .when(!lock, |button| {
                    button
                        .focusable()
                        .tab_stop(true)
                        .cursor_pointer()
                        .focus_visible(|style| style.bg(blue.opacity(0.25)))
                        .on_click(cx.listener(move |console, _, _, cx| {
                            console.receiver.tune(memory);
                            cx.notify();
                        }))
                })
        })
    }
}

impl Render for Intercept {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.motion.follow(true, cx, |console, ms, _| {
            console.receiver.advance(ms / 1000.0);
        });
        let wide = is_wide(window);
        let receiver = &self.receiver;
        let reception = receiver.receive();
        let (tuned, rssi, open) = (reception.tuned, reception.rssi, reception.open);
        let target = reception.target.as_ref();
        let (mode, lock, capturing) = (receiver.mode, receiver.lock, receiver.capturing);
        let peak = receiver.history.iter().copied().fold(0.0, f64::max);
        let level = || {
            Meter::new(rssi)
                .fill(MeterFill::Segmented)
                .om(MeterOm::new()
                    .peak(peak)
                    .threshold(receiver.squelch)
                    .scale(false))
        };
        let settings = || SwitchOm::new().label(true).state(true);

        // The spectrum, and what follows from it.
        let ends = (reception.at(0.0), reception.at(BINS as f64 - 1.0));
        let axis = Part::with(move |axis: Scale| {
            axis.ticks([ends.0, tuned, ends.1])
                .format(|mhz| format!("{mhz:.2}"))
        });
        let passband = receiver.passband;
        let band = Interval::new(reception.at(passband.start), reception.at(passband.end));
        let spectrum = Spectrum::new(reception.spectrum.clone())
            .width(PLOT)
            .height(84.0)
            .span(ends)
            .band(band)
            .cursor(target.map(|target| target.mhz))
            .om(SpectrumOm::new()
                .peaks(receiver.peaks.clone())
                .waterfall(receiver.fall.iter().cloned())
                .axis(axis));
        let filter = RangeSelector::new("passband", "PASSBAND", passband)
            .length(PLOT)
            .range(0, BINS as u32)
            .min_span(1)
            .on_change(edit(cx, |it: &mut Self, band| it.receiver.passband = band))
            .om(RangeSelectorOm::new().endpoints(true).span(true));
        let frequency = |mhz: f64, state| FrequencyTag::new(format!("{mhz:.3}")).state(state);
        let frequencies = row()
            .child(frequency(tuned, FrequencyTagState::Live).id("tuned"))
            .children(target.map(|target| frequency(target.mhz, FrequencyTagState::Selected)))
            .children(self.memories(cx));
        let history = Sparkline::new(receiver.history.clone())
            .width(PLOT)
            .height(32.0)
            .range(0, 100)
            .plot(Plot::Stepped)
            .om(SparklineOm::new().latest(true).extrema(true));
        let live = if receiver.radio == 0.0 {
            LiveState::Offline
        } else if capturing {
            LiveState::Live
        } else {
            LiveState::Held
        };
        let captured = if capturing {
            receiver.t - receiver.capture_start
        } else {
            0.0
        };
        let numbers = row()
            .child(Delta::new(receiver.baseline, rssi).om(DeltaOm::new().current(true)))
            .child(Counter::new(receiver.decoded % 64, 64))
            .child(Live::new(live).id("live"))
            .child(Time::elapsed(captured).om(TimeOm::new().label("CAPT")));
        let spectrum = panel("SPECTRUM")
            .child(spectrum)
            .child(filter)
            .child(frequencies)
            .child(history)
            .child(level().length(PLOT).id("rssi").aria_label("RSSI meter"))
            .child(numbers);

        // Where the signals come from.
        let blips = reception.emitters.iter().zip(&reception.active);
        let blips: Vec<ScopeBlip> = blips
            .map(|(emitter, active)| {
                let (east, north) = emitter.bearing.to_radians().sin_cos();
                let place = |along: f64| super::motion::round(along * emitter.range);
                let blip = ScopeBlip::new(
                    emitter.id.clone(),
                    (place(east), place(north)),
                    emitter.mode.kind(),
                );
                if target.is_some_and(|target| target.id == emitter.id) {
                    blip.tone(Tone::Pink).tag(emitter.id.clone())
                } else if *active {
                    blip
                } else {
                    blip.tone(Tone::Muted)
                }
            })
            .collect();
        let scope = Scope::new("bearing", blips)
            .size(140.0)
            .angle((receiver.t * 72.0) % 360.0)
            .om(ScopeOm::new().tags(true).range_grid(true));
        let drift = reception.drift();
        let state = |selected| {
            if selected {
                DataTagState::Selected
            } else {
                DataTagState::Idle
            }
        };
        let sign = if drift > 0.0 { "+" } else { "" };
        let tags = column()
            .w_auto()
            .child(
                DataTag::new("RSSI")
                    .value(rssi)
                    .state(state(open))
                    .id("rssi-tag"),
            )
            .child(DataTag::new("SNR").value(format!("{} DB", reception.snr)))
            .child(
                DataTag::new("DRIFT")
                    .value(format!("{sign}{drift} K"))
                    .state(state(drift.abs() > 20.0)),
            )
            .child(
                DataTag::new("BER")
                    .value(reception.error_rate(mode))
                    .state(if lock {
                        DataTagState::Pinned
                    } else {
                        DataTagState::Idle
                    }),
            )
            .child(chip(
                "TGT",
                target.map_or("--".into(), |target| target.id.clone()),
                target.is_some(),
            ))
            .child(chip("BW", format!("{}K", receiver.bandwidth()), true));
        let bearing = panel("BEARING").child(scope).child(tags);

        // The controls.
        let strip = |id, label, value: f64, set: fn(&mut Receiver, f64)| {
            Fader::new(id, label, value)
                .orientation(Orientation::Vertical)
                .on_change(edit(cx, move |it: &mut Self, value| {
                    set(&mut it.receiver, value);
                }))
        };
        let parts = || FaderOm::new().label(true).value(true);
        let place = |width: f32, fader: Fader| div().flex_none().w(px(width)).child(fader);
        let gain = strip("gain", "GAIN", receiver.gain, |it, to| it.gain = to).om(parts());
        let squelch = strip("squelch", "SQL", receiver.squelch, |it, to| it.squelch = to)
            .om(parts().peak(Value::new(rssi)));
        let intermediate = strip("if", "IF", receiver.intermediate, |it, to| {
            it.intermediate = to;
        })
        .om(parts());
        let radio = strip("rf", "RF", receiver.radio, |it, to| it.radio = to).om(parts());
        let chain = row()
            .items_start()
            .child(place(32.0, gain))
            .child(place(56.0, squelch))
            .child(place(20.0, intermediate))
            .child(place(20.0, radio))
            .child(
                level()
                    .orientation(Orientation::Vertical)
                    .id("strength")
                    .aria_label("Signal strength"),
            );
        let chain = panel("RF CHAIN").child(chain);

        let megahertz =
            Part::with(move |value: Value| value.format(move |_| format!("{tuned:.2}")));
        let coarse = Encoder::new("coarse", "COARSE", receiver.coarse)
            .disabled(lock)
            .on_change(edit(cx, |it: &mut Self, value| it.receiver.coarse = value))
            .om(EncoderOm::new().label(true).value(megahertz));
        let fine = Encoder::new("fine", "FINE", receiver.fine)
            .disabled(lock)
            .on_change(edit(cx, |it: &mut Self, value| it.receiver.fine = value))
            .om(EncoderOm::new()
                .label(true)
                .value(true)
                .delta(Delta::new(50, receiver.fine)));
        let modes = Mode::ALL.map(|mode| SelectorOption::new(mode.name(), mode.name()));
        let modes = Selector::new("mode", "MODE", mode.name(), modes)
            .columns(5)
            .on_change(edit(cx, |it: &mut Self, name: SharedString| {
                if let Some(mode) = Mode::parse(&name) {
                    it.receiver.mode = mode;
                }
            }));
        let tune = panel("TUNE")
            .child(row().items_start().child(coarse).child(fine))
            .child(modes)
            .child(chip(
                "TGT",
                target.map_or("--", |target| target.mode.name()),
                target.is_some_and(|target| target.mode == mode),
            ));

        let switch = |id, label, on, set: fn(&mut Receiver, bool)| {
            Switch::new(id, label, on)
                .on_change(edit(cx, move |it: &mut Self, on| set(&mut it.receiver, on)))
                .om(settings())
        };
        let switches = column()
            .child(switch("agc", "AGC", receiver.agc, |it, on| it.agc = on))
            .child(switch("notch", "NOTCH", receiver.notch, |it, on| {
                it.notch = on;
            }))
            .child(switch("gate", "SQL", receiver.gate, |it, on| it.gate = on))
            .child(switch("lock", "LOCK", lock, Receiver::set_lock));
        let width = if wide {
            148.0
        } else {
            super::deck_width(window)
        };
        let squelch = if open { "OPEN" } else { "SHUT" };
        let status = Status::new([("SQL", squelch), ("RATE", "2.4M"), ("DEPTH", "12B")])
            .treatment(Treatment::Accent)
            .min_width(inside(width));
        let path = panel("PATH").child(switches).child(status);

        let mut pads = PADS
            .iter()
            .zip(keys())
            .enumerate()
            .map(|(index, (pad, key))| {
                TriggerPad::new(*pad, *pad)
                    .width(72.0)
                    .on_hit(cx.listener(move |console, _, _, cx| {
                        console.hit(index, cx);
                        cx.notify();
                    }))
                    .om(TriggerPadOm::new().binding(Binding::key(key.key).face(key.face)))
            });
        let mut pair = || {
            let pads = pads.by_ref().take(2);
            div().flex().gap(px(1.0)).children(pads)
        };
        let pads = div()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .child(pair())
            .child(pair());
        let word = |state| StateLamp::new(state).om(StateLampOm::new().word(true));
        let lamps = row()
            .child(word(LampState::from(open)))
            .child(word(if lock {
                LampState::Selected
            } else if capturing {
                LampState::Pending
            } else {
                LampState::Off
            }));
        let actions = panel("ACTIONS").child(pads).child(lamps);

        // What it heard.
        let tracks = Lane::ALL.map(|lane| {
            let events = receiver.lane(lane).iter().copied();
            LaneTrack::new(lane.name(), lane.name(), events)
        });
        let now = LanePlayhead::new(receiver.t - 0.1)
            .with(|playhead| playhead.om(PlayheadOm::new().now(false)));
        let lanes = EventLanes::new(tracks, (receiver.t - SPAN, receiver.t))
            .length(PLOT)
            .label_width(44.0)
            .om(EventLanesOm::new().labels(true).playhead(now));
        let burst = panel("BURST").child(lanes);

        let state = if lock { "LOCKED" } else { "TUNE" };
        let field = TextInput::new("command", "FREQ / FILTER", self.command.clone())
            .placeholder("433.920  BW 200  PSK")
            .max_length(20)
            .on_change(edit(cx, |it: &mut Self, text| it.command = text))
            .on_submit(cx.listener(|console, _, _, cx| {
                console.submit();
                cx.notify();
            }))
            .om(TextInputOm::new().mode(state).target("RX 01"));
        let failed = receiver.reply.starts_with("ERR");
        let reply = Label::new(receiver.reply.clone())
            .tone(if failed { Tone::Red } else { Tone::Green })
            .id("reply");
        let entries: Vec<LogEntry> = receiver
            .entries
            .iter()
            .map(|entry| {
                LogEntry::new(entry.id, entry.text.clone())
                    .time(entry.time)
                    .source(entry.source)
                    .level(entry.level)
            })
            .collect();
        let command = panel("CMD")
            .child(row().child(field).child(reply))
            .child(Log::new("log", "Receiver log", entries).lines(5));

        let fps = self.clock.fps(cx).hz();
        let header = Header::new("SDR INTERCEPT").om(HeaderOm::new()
            .keys(FaceKeys::new(keys()))
            .status(format!("RX 01  /  {tuned:.3} MHZ  /  {}", mode.name()))
            .readouts(HeaderReadouts::new(15, fps)));
        let deck = deck(
            wide,
            [
                &[
                    ("spectrum", None),
                    ("scope", Some(211.0)),
                    ("tuning", Some(220.0)),
                    ("frontend", Some(160.0)),
                    ("switches", Some(148.0)),
                ],
                &[
                    ("log", None),
                    ("pads", Some(211.0)),
                    ("command", Some(530.0)),
                ],
            ],
            [
                spectrum.at("spectrum"),
                bearing.at("scope"),
                chain.at("frontend"),
                tune.at("tuning"),
                path.at("switches"),
                actions.at("pads"),
                burst.at("log"),
                command.at("command"),
            ],
        );
        let name = ["intercept", "01", "RF SPECTRUM / SIGNAL INTERCEPT"];
        console(name, header, deck, &self.focus, (&keys(), Self::hit), cx)
            .child(self.motion.watch(cx, |console| &mut console.motion))
    }
}

/// A chip as wide as its words, bright while it is `on`.
fn chip(label: &'static str, value: impl Into<SharedString>, on: bool) -> Chip {
    let treatment = if on {
        Treatment::Inverse
    } else {
        Treatment::Plain
    };
    Chip::new(label, value.into())
        .treatment(treatment)
        .min_width(0.0)
}
