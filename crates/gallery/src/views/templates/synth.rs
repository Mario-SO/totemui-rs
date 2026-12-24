//! A playable synth. It needs its two companions: `synth/dsp.rs` makes the sound, and
//! `synth/audio.rs` plays it.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use gpui::{
    Context, Div, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent,
    ParentElement, Render, SharedString, Styled, Subscription, Task, Window, div, px,
};
use totemui::{
    Button, Clock, Curve, Encoder, EncoderOm, Envelope, EnvelopeOm, EnvelopeShape, Label, Meter,
    MeterFill, MeterOm, Piano, PianoNames, PianoNote, PianoOm, Playback, Selector, SelectorOption,
    StepGrid, StepPattern, StepTrack, Stepper, Tone, Transport, TransportCommand, Value, Waveform,
    prelude::*,
};

use super::layout::{FRAME, GAP, WIDE, bar, panel, panels, row, screen, ticker};

pub mod audio;
pub mod dsp;

use audio::{Audio, WINDOW};
use dsp::{Command, Note, Tuning, Wave};

const WAVES: [(&str, &str, Wave); 4] = [
    ("sine", "SIN", Wave::Sine),
    ("triangle", "TRI", Wave::Triangle),
    ("sawtooth", "SAW", Wave::Sawtooth),
    ("square", "SQR", Wave::Square),
];

/// The tracks of the sequencer, from the top.
const TRACKS: [(&str, u8, Tone); 4] = [
    ("C5", 72, Tone::Pink),
    ("G4", 67, Tone::Blue),
    ("D#4", 63, Tone::Green),
    ("C4", 60, Tone::Red),
];
const RIFF: [&str; TRACKS.len()] = [
    "0010000100100001",
    "0100100001001000",
    "0001001000010010",
    "1000010010000100",
];
pub const STEPS: usize = 16;

/// The home row plays white keys, as in most music software. From left to right these are the
/// notes from C4 to C5.
const TYPED: [&str; 13] = [
    "a", "w", "s", "e", "d", "f", "t", "g", "y", "h", "u", "j", "k",
];
const FIRST_TYPED: u8 = 60;

fn riff() -> StepPattern {
    RIFF.map(|row| row.chars().map(|cell| cell == '1').collect())
        .into()
}

/// A note of the pattern, and when it starts and ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub pitch: u8,
    pub start: f64,
    pub end: f64,
}

/// Plays the pattern a little ahead of time. A timer in a window comes late now and then, but the
/// notes it has already handed over are played on the sample.
#[derive(Debug)]
pub struct Sequencer {
    /// When the next step sounds, and which one it is.
    next: f64,
    index: usize,
    /// The steps that were handed over and have not sounded yet.
    ahead: VecDeque<(f64, usize)>,
}

/// How far ahead notes are handed over in seconds, and how often there is a look at the time.
const AHEAD: f64 = 0.12;
const LOOK: Duration = Duration::from_millis(25);

impl Sequencer {
    /// Start on the first step, in a moment.
    pub fn new(now: f64) -> Self {
        Self {
            next: now + 0.05,
            index: 0,
            ahead: VecDeque::new(),
        }
    }

    /// The notes to hand over now.
    pub fn beats(&mut self, now: f64, tempo: f64, pattern: &StepPattern) -> Vec<Beat> {
        // Four steps to a beat.
        let length = 60.0 / tempo / 4.0;
        let mut beats = Vec::new();
        while self.next < now + AHEAD {
            for (row, (_, pitch, _)) in pattern.iter().zip(TRACKS) {
                if row[self.index] {
                    beats.push(Beat {
                        pitch,
                        start: self.next,
                        end: self.next + length * 0.8,
                    });
                }
            }
            self.ahead.push_back((self.next, self.index));
            self.next += length;
            self.index = (self.index + 1) % STEPS;
        }
        beats
    }

    /// The step that began to sound since the last call.
    pub fn sounding(&mut self, now: f64) -> Option<usize> {
        let mut step = None;
        while let Some((at, index)) = self.ahead.front().copied()
            && at <= now
        {
            step = Some(index);
            self.ahead.pop_front();
        }
        step
    }
}

/// Half of the samples, from where the wave first rises through zero. So it holds still.
pub fn steady(samples: &[f32]) -> &[f32] {
    let half = samples.len() / 2;
    let rises = |index: &usize| samples[*index] <= 0.0 && samples[index + 1] > 0.0;
    let start = (0..half).find(rises).unwrap_or(0);
    &samples[start..start + half]
}

/// How far to fill the output meter, in percent.
pub fn loudness(samples: &[f32]) -> f64 {
    let peak = samples.iter().fold(0.0, |peak: f32, n| peak.max(n.abs()));
    (140.0 * f64::from(peak)).min(100.0)
}

/// What holds a note down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Owner {
    Typed(u8),
    Piano(u8),
}

pub struct Synth {
    wave: SharedString,
    tuning: Tuning,
    envelope: EnvelopeShape,
    pattern: StepPattern,
    tempo: f64,
    step: usize,
    /// The sequencer, and the timer that asks it for notes.
    playing: Option<(Sequencer, Task<()>)>,
    /// The note that each held key plays.
    held: HashMap<Owner, u64>,
    notes: u64,
    /// The last samples, and how loud they are.
    trace: Vec<f32>,
    level: f64,
    /// Opened by the first note.
    audio: Option<Audio>,
    focus: FocusHandle,
    _ticker: Option<Subscription>,
    _subscriptions: [Subscription; 2],
}

impl Synth {
    pub fn new(clock: &Clock, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        // A key that comes up elsewhere is never heard of.
        let subscriptions = [
            cx.on_focus_out(&focus, window, |_, _, window, cx| {
                // This is called while the window draws, which is too late to ask for a redraw.
                cx.defer_in(window, |synth, _, cx| synth.lift_typed(cx));
            }),
            cx.observe_window_activation(window, |synth, window, cx| {
                if !window.is_window_active() {
                    synth.lift_typed(cx);
                }
            }),
        ];
        Self {
            wave: "sawtooth".into(),
            tuning: Tuning {
                cutoff: 2400.0,
                resonance: 30.0,
                volume: 60.0,
            },
            envelope: EnvelopeShape {
                attack: 0.01,
                decay: 0.3,
                sustain: 0.4,
                release: 0.4,
            },
            pattern: riff(),
            tempo: 112.0,
            step: 0,
            playing: None,
            held: HashMap::new(),
            notes: 0,
            trace: vec![0.0; WINDOW / 2],
            level: 0.0,
            audio: None,
            focus,
            _ticker: ticker(clock, cx, |synth, _, cx| synth.watch(cx)),
            _subscriptions: subscriptions,
        }
    }

    /// Put focus where the A to K keys play.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// The device, opened if this is the first note or the last device is gone.
    fn audio(&mut self, cx: &mut Context<Self>) -> &mut Audio {
        if self.audio.as_ref().is_some_and(Audio::is_lost) {
            self.audio = None;
            self.held.clear();
        }
        let (tuning, now) = (self.tuning, cx.background_executor().now());
        self.audio.get_or_insert_with(|| Audio::open(tuning, now))
    }

    fn time(&mut self, cx: &mut Context<Self>) -> f64 {
        let now = cx.background_executor().now();
        self.audio(cx).time(now)
    }

    /// Play a note, and return its id.
    fn start(&mut self, pitch: u8, velocity: f64, at: f64, cx: &mut Context<Self>) -> u64 {
        let wave = WAVES.iter().find(|(id, ..)| self.wave == *id);
        self.notes += 1;
        let note = Note {
            id: self.notes,
            pitch,
            velocity,
            wave: wave.map_or(Wave::Sine, |(.., wave)| *wave),
            envelope: self.envelope,
            at,
        };
        self.audio(cx).send(Command::Start(note));
        note.id
    }

    fn press(&mut self, owner: Owner, velocity: f64, cx: &mut Context<Self>) {
        let (Owner::Typed(pitch) | Owner::Piano(pitch)) = owner;
        let now = self.time(cx);
        if !self.held.contains_key(&owner) {
            let note = self.start(pitch, velocity, now, cx);
            self.held.insert(owner, note);
            cx.notify();
        }
    }

    fn lift(&mut self, owner: Owner, cx: &mut Context<Self>) {
        if let Some(note) = self.held.remove(&owner) {
            let now = self.time(cx);
            self.audio(cx).send(Command::End(note, now));
            cx.notify();
        }
    }

    fn lift_typed(&mut self, cx: &mut Context<Self>) {
        for index in 0..TYPED.len() as u8 {
            self.lift(Owner::Typed(FIRST_TYPED + index), cx);
        }
    }

    fn play(&mut self, cx: &mut Context<Self>) {
        let now = self.time(cx);
        let timer = cx.spawn(async move |synth, cx| {
            while synth.update(cx, Self::sequence).is_ok() {
                cx.background_executor().timer(LOOK).await;
            }
        });
        self.playing = Some((Sequencer::new(now), timer));
        cx.notify();
    }

    /// Hand over the notes that are due soon, and show the step that sounds.
    fn sequence(&mut self, cx: &mut Context<Self>) {
        // Another device starts its clock anew.
        let restart = self.audio.as_ref().is_none_or(Audio::is_lost);
        let now = self.time(cx);
        let Some((sequencer, _)) = &mut self.playing else {
            return;
        };
        if restart {
            *sequencer = Sequencer::new(now);
        }
        let step = sequencer.sounding(now);
        for beat in sequencer.beats(now, self.tempo, &self.pattern) {
            let note = self.start(beat.pitch, 0.7, beat.start, cx);
            self.audio(cx).send(Command::End(note, beat.end));
        }
        if let Some(step) = step {
            self.step = step;
            cx.notify();
        }
    }

    fn command(&mut self, command: TransportCommand, cx: &mut Context<Self>) {
        match command {
            TransportCommand::Play => self.play(cx),
            TransportCommand::Pause | TransportCommand::Stop => {
                self.playing = None;
                self.step = 0;
            }
            TransportCommand::Back => self.step = (self.step + STEPS - 1) % STEPS,
            TransportCommand::Forward => self.step = (self.step + 1) % STEPS,
        }
        cx.notify();
    }

    /// Look at the last samples.
    fn watch(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(audio) = &mut self.audio else {
            return;
        };
        audio.time(now);
        let samples = audio.samples();
        let level = loudness(&samples);
        // Silence looks the same every time.
        if level > 0.0 || self.level > 0.0 {
            self.level = level;
            self.trace = steady(&samples).to_vec();
            cx.notify();
        }
    }

    fn tune(&mut self, change: impl FnOnce(&mut Tuning), cx: &mut Context<Self>) {
        change(&mut self.tuning);
        let command = Command::Tune(self.tuning);
        if let Some(audio) = &mut self.audio {
            audio.send(command);
        }
        cx.notify();
    }

    fn type_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        let shortcut = modifiers.platform || modifiers.control || modifiers.alt;
        if let Some(note) = typed(&event.keystroke.key)
            && !shortcut
            && !event.is_held
        {
            self.press(Owner::Typed(note), 0.8, cx);
        }
    }

    fn header(&self) -> Div {
        let output = Meter::new(self.level)
            .fill(MeterFill::Segmented)
            .length(180.0)
            .om(MeterOm::new().scale(false).threshold(90.0))
            .id("output")
            .aria_label("Output");
        bar()
            .child(
                row()
                    .child(Value::new("POLY-4"))
                    .child(Label::new("PLAY A KEY OR START THE SEQUENCE").tone(Tone::Muted)),
            )
            .child(output)
    }

    fn tone(&self, cx: &mut Context<Self>) -> Div {
        let waves = WAVES.map(|(id, label, _)| SelectorOption::new(id, label));
        let wave = Selector::new("wave", "Wave", self.wave.clone(), waves).on_change(cx.listener(
            |synth, wave: &SharedString, _, cx| {
                synth.wave = wave.clone();
                cx.notify();
            },
        ));
        let parts = || EncoderOm::new().label(true).value(true);
        let cutoff = Encoder::new("cutoff", "CUTOFF", self.tuning.cutoff)
            .range(80, 12_000)
            .curve(Curve::Log)
            .default_value(2400)
            .on_change(cx.listener(|synth, cutoff: &f64, _, cx| {
                synth.tune(|tuning| tuning.cutoff = *cutoff, cx);
            }))
            .om(parts());
        let resonance = Encoder::new("resonance", "RESONANCE", self.tuning.resonance)
            .default_value(30)
            .on_change(cx.listener(|synth, resonance: &f64, _, cx| {
                synth.tune(|tuning| tuning.resonance = *resonance, cx);
            }))
            .om(parts());
        let volume = Encoder::new("volume", "VOLUME", self.tuning.volume)
            .default_value(60)
            .on_change(cx.listener(|synth, volume: &f64, _, cx| {
                synth.tune(|tuning| tuning.volume = *volume, cx);
            }))
            .om(parts());
        div()
            .child(wave)
            .child(row().child(cutoff).child(resonance).child(volume))
    }

    fn envelope(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let envelope = Envelope::new("envelope", "Amp", self.envelope)
            .width(width.min(280.0))
            .height(90.0)
            .on_change(cx.listener(|synth, envelope: &EnvelopeShape, _, cx| {
                synth.envelope = *envelope;
                cx.notify();
            }))
            .om(EnvelopeOm::new().values(true));
        div().child(envelope)
    }

    fn sequence_panel(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let playing = self.playing.is_some();
        let playback = if playing {
            Playback::Playing
        } else {
            Playback::Stopped
        };
        let transport = Transport::new(
            "transport",
            "Sequence",
            playback,
            self.step as f64,
            STEPS as f64,
        )
        .on_command(cx.listener(|synth, command: &TransportCommand, _, cx| {
            synth.command(*command, cx);
        }));
        let tempo = Stepper::new("tempo", "BPM", self.tempo)
            .range(60, 180)
            .step(4)
            .on_change(cx.listener(|synth, tempo: &f64, _, cx| {
                synth.tempo = *tempo;
                cx.notify();
            }));
        let clear = Button::new("clear", "CLEAR").on_click(cx.listener(|synth, _, _, cx| {
            synth.pattern = vec![vec![false; STEPS]; TRACKS.len()];
            cx.notify();
        }));
        let tracks = TRACKS.map(|(name, _, tone)| StepTrack::new(name, name).tone(tone));
        let cell = ((width - 40.0) / STEPS as f32).floor().clamp(12.0, 26.0);
        let grid = StepGrid::new("pattern", "Sequence", tracks, self.pattern.clone())
            .step(playing.then_some(self.step))
            .cell(cell)
            .on_change(cx.listener(|synth, pattern: &StepPattern, _, cx| {
                synth.pattern.clone_from(pattern);
                cx.notify();
            }));
        div()
            .child(row().child(transport).child(tempo).child(clear))
            .child(grid)
    }

    fn keys(&self, width: f32, cx: &mut Context<Self>) -> Div {
        // Three octaves, or two when there is less room, and the white keys in them.
        let (last, whites) = if width > 420.0 {
            (84, 22.0)
        } else {
            (72, 15.0)
        };
        let typed = self.held.keys().filter_map(|owner| match owner {
            Owner::Typed(note) => Some(*note),
            Owner::Piano(_) => None,
        });
        let piano = Piano::new("piano", "Keys")
            .range(48, last)
            .cell((width / whites).floor().max(12.0))
            .height(96.0)
            .active(typed)
            .on_note_on(cx.listener(|synth, key: &PianoNote, _, cx| {
                synth.press(Owner::Piano(key.note), key.velocity, cx);
            }))
            .on_note_off(cx.listener(|synth, note: &u8, _, cx| {
                synth.lift(Owner::Piano(*note), cx);
            }))
            .om(PianoOm::new().names(PianoNames::Octaves));
        div().child(piano)
    }

    fn content(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let wide = width >= WIDE;
        let half = if wide {
            ((width - GAP) / 2.0).floor()
        } else {
            width
        };
        let inner = width - FRAME;
        let output = Waveform::new(self.trace.clone())
            .width(inner)
            .height(61.0)
            .bar(0.0);
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(self.header().mb(px(4.0)))
            .child(
                panels(wide)
                    .child(panel("TONE", half, self.tone(cx)))
                    .child(panel(
                        "AMP ENVELOPE",
                        width - if wide { half + GAP } else { 0.0 },
                        self.envelope(half - FRAME, cx),
                    )),
            )
            .child(panel("OUTPUT", width, div().child(output)))
            .child(panel("SEQUENCE", width, self.sequence_panel(inner, cx)))
            .child(panel("KEYS / A TO K", width, self.keys(inner, cx)))
    }
}

/// The note that a key on the computer plays.
fn typed(key: &str) -> Option<u8> {
    let index = TYPED.iter().position(|typed| *typed == key)?;
    Some(FIRST_TYPED + index as u8)
}

impl Render for Synth {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|synth, event, _, cx| synth.type_key(event, cx)))
            .on_key_up(cx.listener(|synth, event: &KeyUpEvent, _, cx| {
                if let Some(note) = typed(&event.keystroke.key) {
                    synth.lift(Owner::Typed(note), cx);
                }
            }))
            .child(screen("Polyphonic synth", cx, |synth, width, _, cx| {
                synth.content(width, cx)
            }))
    }
}
