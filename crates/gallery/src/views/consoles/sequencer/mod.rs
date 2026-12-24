//! 03: a drum machine and synth, sixteen steps long.

use gpui::{Context, FocusHandle, IntoElement, ParentElement, Render, Styled, Window, div, px};
use totemui::{
    Binding, BlipKind, Channel, Chip, Clock, Delta, Encoder, EncoderOm, EventLanes, EventLanesOm,
    Face, FaceKey, FaceKeys, Fader, FaderOm, Header, HeaderOm, HeaderReadouts, LaneEvent,
    LanePlayhead, LaneTrack, Layer, MarkerShape, Meter, MeterFill, MeterOm, Orientation,
    ParallaxContext, PlayheadOm, Plot, Scope, ScopeBlip, ScopeOm, Scrubber, ScrubberOm, Sparkline,
    SparklineOm, StepGrid, StepGridOm, StepPattern, StepTrack, Stepper, StepperOm, Switch,
    SwitchOm, Theme, TimeAxis, TimeAxisTicks, Tone, Transport, TransportCommand, TransportOm,
    Treatment, TriggerPad, TriggerPadOm, Value, ValueOm, prelude::*,
};

use super::motion::{Motion, round};
use super::{column, console, deck, deck_width, edit, inside, is_wide, panel, row};

mod pattern;

use pattern::{STEPS, Sequencer as Synth, Timing, VOICES};

struct Voice {
    name: &'static str,
    lane: &'static str,
    tone: Tone,
    shape: MarkerShape,
    kind: BlipKind,
}

#[rustfmt::skip]
const CAST: [Voice; VOICES] = [
    Voice { name: "KICK", lane: "KCK", tone: Tone::Red, shape: MarkerShape::Square, kind: BlipKind::Diamond },
    Voice { name: "SNARE", lane: "SNR", tone: Tone::Pink, shape: MarkerShape::Diamond, kind: BlipKind::Plus },
    Voice { name: "HAT", lane: "HAT", tone: Tone::Blue, shape: MarkerShape::Tick, kind: BlipKind::Tick },
    Voice { name: "BASS", lane: "BAS", tone: Tone::Green, shape: MarkerShape::Bar, kind: BlipKind::Dot },
    Voice { name: "LEAD", lane: "LED", tone: Tone::Paper, shape: MarkerShape::Plus, kind: BlipKind::Cross },
];

fn keys() -> [FaceKey; VOICES] {
    [
        FaceKey::new("Z", "KICK", Face::Red),
        FaceKey::new("X", "SNARE", Face::Pink),
        FaceKey::new("C", "HAT", Face::Blue),
        FaceKey::new("V", "BASS", Face::Green),
        FaceKey::new("B", "LEAD", Face::Blue),
    ]
}

pub struct Sequencer {
    synth: Synth,
    clock: Clock,
    motion: Motion,
    focus: FocusHandle,
}

impl Sequencer {
    pub fn new(clock: &Clock, cx: &mut Context<Self>) -> Self {
        Self {
            synth: Synth::default(),
            clock: clock.clone(),
            motion: Motion::new(Channel::Motion, clock),
            focus: cx.focus_handle(),
        }
    }

    fn hit(&mut self, voice: usize, _: &mut Context<Self>) {
        self.synth.hit(voice);
    }
}

impl Render for Sequencer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.synth.playing();
        self.motion.follow(playing, cx, |console, ms, _| {
            console.synth.advance(ms / 1000.0);
        });
        let wide = is_wide(window);
        let synth = &self.synth;
        let Timing {
            step_length,
            duration,
            step,
            progress,
        } = synth.timing();
        let channels = synth.channels();
        let (left, right) = synth.outputs();

        // The pattern, twice.
        let rows = CAST.map(|voice| StepTrack::new(voice.name, voice.lane).name(voice.name));
        let grid = StepGrid::new("steps", "Step pattern", rows, synth.pattern.clone())
            .cell(30.0)
            .step(Some(step))
            .on_change(edit(cx, |it: &mut Self, pattern: StepPattern| {
                it.synth.pattern = pattern;
            }))
            .om(StepGridOm::new().lamps(true).playhead(playing));
        let mode = if synth.rec { "WRITE" } else { "EDIT" };
        let grid = panel(format!("STEPS / {mode}")).child(grid);

        let tracks: Vec<LaneTrack> = CAST
            .iter()
            .zip(&synth.pattern)
            .map(|(voice, cells)| {
                let on = cells.iter().enumerate().filter(|(_, on)| **on);
                let events = on.map(|(at, _)| {
                    let sounds = at == step && playing;
                    let tone = if sounds { Tone::Pink } else { voice.tone };
                    LaneEvent::new(at as f64, voice.shape).tone(tone)
                });
                LaneTrack::new(voice.name, voice.lane, events)
            })
            .collect();
        let now = LanePlayhead::new(progress - 0.5)
            .with(|playhead| playhead.om(PlayheadOm::new().now(false)));
        let lanes = EventLanes::new(tracks, (-0.5, STEPS as f64 - 0.5))
            .length(240.0)
            .label_width(44.0)
            .om(EventLanesOm::new().labels(true).playhead(now));
        let axis = TimeAxis::new(synth.position, duration.ceil())
            .length(284.0)
            .ticks(TimeAxisTicks::Major);
        let lanes = panel("LANES").child(lanes).child(axis);

        let pads = CAST.iter().zip(keys()).enumerate();
        let pads = pads.map(|(index, (voice, key))| {
            TriggerPad::new(voice.name, voice.name)
                .width(72.0)
                .on_hit(cx.listener(move |console, _, _, cx| {
                    console.synth.hit(index);
                    cx.notify();
                }))
                .om(TriggerPadOm::new().binding(Binding::key(key.key).face(key.face)))
        });
        let pads = panel("PADS").child(row().gap(px(1.0)).children(pads));

        // The voice.
        let knob = |id, label, value: f64, set: fn(&mut Synth, f64)| {
            Encoder::new(id, label, value)
                .on_change(edit(cx, move |it: &mut Self, value| {
                    set(&mut it.synth, value);
                }))
                .om(EncoderOm::new().label(true).value(true))
        };
        let knobs = row()
            .items_start()
            .child(knob("cutoff", "CUT", synth.cutoff, |it, to| it.cutoff = to))
            .child(
                knob("resonance", "RES", synth.resonance, |it, to| {
                    it.resonance = to;
                })
                .range(0, 95),
            )
            .child(knob("drive", "DRV", synth.drive, |it, to| it.drive = to))
            .child(knob("lfo", "LFO", synth.lfo, |it, to| it.lfo = to))
            .child(knob("decay", "DEC", synth.decay, |it, to| it.decay = to));
        let wave = Sparkline::new(synth.waveform())
            .range(0, 100)
            .plot(Plot::Stepped)
            .om(SparklineOm::new().latest(true));
        let filter = panel("FILTER").child(knobs).child(wave);

        let turn = step as f64 / STEPS as f64;
        let orbit: Vec<ScopeBlip> = CAST
            .iter()
            .enumerate()
            .map(|(index, voice)| {
                let angle = (turn + index as f64 / VOICES as f64) * std::f64::consts::TAU;
                let radius = 12.0 + channels[index] * 0.48;
                let at = (round(angle.sin() * radius), round(angle.cos() * radius));
                let envelope = synth.envelopes[index];
                let tone = if envelope > 0.5 {
                    voice.tone
                } else {
                    Tone::Muted
                };
                let blip = ScopeBlip::new(voice.name, at, voice.kind).tone(tone);
                if envelope > 0.8 {
                    blip.tag(voice.name)
                } else {
                    blip
                }
            })
            .collect();
        let orbit = Scope::new("orbit", orbit)
            .angle(turn * 360.0)
            .om(ScopeOm::new().tags(true));
        let line = Theme::of(cx).line;
        let depth = div()
            .flex()
            .size(px(128.0))
            .opacity(0.35)
            .children((0..8).map(|_| {
                div()
                    .flex_none()
                    .w(px(16.0))
                    .h_full()
                    .child(div().w(px(1.0)).h_full().bg(line))
            }));
        let stack = ParallaxContext::new("depth", &self.clock)
            .travel(3.0)
            .disabled(!playing)
            .size(px(128.0))
            .child(div().absolute().inset_0().child(Layer::new(-1.0, depth)))
            .child(div().absolute().inset_0().child(Layer::new(1.0, orbit)));
        let sum = Value::new(left + right)
            .treatment(Treatment::Accent)
            .om(ValueOm::new().prefix("SUM").unit("VU"));
        let orbit = panel("ORBIT").child(stack).child(sum);

        // The mix.
        let bar = |id: String, name: String, value: f64, peak: Option<f64>| {
            Meter::new(value)
                .orientation(Orientation::Vertical)
                .fill(MeterFill::Segmented)
                .om(MeterOm::new().peak(peak).scale(false))
                .id(id)
                .aria_label(name)
        };
        let strips = CAST.iter().enumerate().map(|(index, voice)| {
            let fader = Fader::new(voice.lane, voice.lane, synth.levels[index])
                .orientation(Orientation::Vertical)
                .on_change(edit(cx, move |it: &mut Self, level| {
                    it.synth.levels[index] = level;
                }))
                .om(FaderOm::new().label(true).value(true));
            let name = format!("{} level", voice.name);
            let meter = bar(name.clone(), name, channels[index], None);
            div()
                .flex()
                .items_start()
                .gap(px(1.0))
                .child(div().w(px(24.0)).child(fader))
                .child(meter)
        });
        let peak = Some(left.max(right));
        let outputs = div()
            .flex()
            .items_start()
            .gap(px(2.0))
            .child(bar("left".into(), "Left output".into(), left, peak))
            .child(bar("right".into(), "Right output".into(), right, peak));
        let mix = div()
            .flex()
            .items_start()
            .gap(px(3.0))
            .children(strips)
            .child(outputs);
        let mix = panel("MIX").child(mix);

        // The transport.
        let transport = Transport::new(
            "transport",
            "Pattern transport",
            synth.playback,
            synth.position,
            duration,
        )
        .on_command(edit(cx, |it: &mut Self, command: TransportCommand| {
            it.synth.command(command);
        }))
        .om(TransportOm::new().status(true).clock(true).progress(true));
        let position = Scrubber::new("position", "Pattern position", synth.position, duration)
            .step(step_length)
            .on_change(edit(cx, |it: &mut Self, at| it.synth.position = at))
            .om(ScrubberOm::new().timecode(true));
        let stepper = |id, label, value: f64, set: fn(&mut Synth, f64)| {
            Stepper::new(id, label, value).on_change(edit(cx, move |it: &mut Self, value| {
                set(&mut it.synth, value);
            }))
        };
        let numbers = column()
            .child(
                stepper("bpm", "BPM", synth.bpm, |it, to| it.bpm = to)
                    .range(60, 200)
                    .default_value(124)
                    .om(StepperOm::new()
                        .label(true)
                        .delta(Delta::new(124, synth.bpm))),
            )
            .child(
                stepper("swing", "SWING", synth.swing, |it, to| it.swing = to)
                    .range(0, 60)
                    .step(4)
                    .default_value(12)
                    .om(StepperOm::new().label(true)),
            )
            .child(
                stepper("octave", "OCT", synth.octave, |it, to| it.octave = to)
                    .range(-2, 2)
                    .default_value(0)
                    .om(StepperOm::new().label(true)),
            );
        let transport = panel("XPORT")
            .child(transport)
            .child(position)
            .child(numbers);

        // The switches, and what is patched into what.
        let switch = |id, label, on, set: fn(&mut Synth, bool)| {
            Switch::new(id, label, on)
                .on_change(edit(cx, move |it: &mut Self, on| set(&mut it.synth, on)))
                .om(SwitchOm::new().label(true).state(true))
        };
        let switches = column()
            .child(switch("sync", "SYNC", synth.sync, |it, on| it.sync = on))
            .child(switch("bypass", "BYPASS", synth.bypass, |it, on| {
                it.bypass = on;
            }))
            .child(switch("arp", "ARP", synth.arp, |it, on| it.arp = on))
            .child(switch("rec", "REC", synth.rec, |it, on| it.rec = on));
        let width = inside(if wide { 148.0 } else { deck_width(window) });
        let chip = |label: &'static str, value: String, treatment| {
            Chip::new(label, value)
                .treatment(treatment)
                .min_width(width)
                .id(label)
        };
        let accent = |on| {
            if on {
                Treatment::Accent
            } else {
                Treatment::Plain
            }
        };
        let sign = if synth.octave >= 0.0 { "+" } else { "" };
        let filtered = if synth.bypass { "BYP" } else { "LP24" };
        let arp = if synth.arp { "ON" } else { "OFF" };
        let patch = column()
            .mt(px(4.0))
            .child(chip(
                "OSC",
                format!("SAW{sign}{}", synth.octave),
                Treatment::Inverse,
            ))
            .child(chip("VCF", filtered.into(), accent(!synth.bypass)))
            .child(chip("LFO", synth.lfo.to_string(), Treatment::Inverse))
            .child(chip("ENV", format!("D{}", synth.decay), Treatment::Inverse))
            .child(chip(
                "STEP",
                format!("{:02}/16", step + 1),
                Treatment::Inverse,
            ))
            .child(chip("ARP", arp.into(), accent(synth.arp)));
        let modes = panel("MODE").child(switches).child(patch);

        let fps = self.clock.fps(cx).hz();
        let state = if synth.rec { "REC" } else { "PLAY" };
        let header = Header::new("PATTERN A1").om(HeaderOm::new()
            .keys(FaceKeys::new(keys()))
            .status(format!(
                "{} BPM  /  STEP {:02}  /  {state}",
                synth.bpm,
                step + 1
            ))
            .readouts(HeaderReadouts::new(15, fps)));
        let deck = deck(
            wide,
            [
                &[
                    ("steps", Some(520.0)),
                    ("lanes", None),
                    ("voice", Some(240.0)),
                    ("scope", Some(148.0)),
                ],
                &[
                    ("pads", Some(520.0)),
                    ("mixer", None),
                    ("transport", Some(240.0)),
                    ("mode", Some(148.0)),
                ],
            ],
            [
                grid.at("steps"),
                pads.at("pads"),
                lanes.at("lanes"),
                filter.at("voice"),
                orbit.at("scope"),
                mix.at("mixer"),
                transport.at("transport"),
                modes.at("mode"),
            ],
        );
        let name = ["sequencer", "03", "MODULAR SYNTH / SEQUENCER"];
        console(name, header, deck, &self.focus, (&keys(), Self::hit), cx)
            .child(self.motion.watch(cx, |console| &mut console.motion))
    }
}
