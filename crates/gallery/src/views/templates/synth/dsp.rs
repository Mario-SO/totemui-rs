//! The sound of the synth, one sample at a time: oscillators with an envelope each, a low-pass
//! filter, a volume and a compressor.
//!
//! It behaves like the same graph in Web Audio, and knows nothing about audio devices. Nothing
//! here allocates or waits once an [`Engine`] exists, so an audio callback can run it.

use std::f64::consts::{FRAC_PI_2, TAU};

use totemui::EnvelopeShape;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    Sawtooth,
    Square,
}

/// Browsers turn waves with jumps down, to make room for the ripples next to a jump.
const HEADROOM: f64 = 0.848;

impl Wave {
    /// The level at `phase`, from 0 to 1, of a wave that moves on by `step` with each sample.
    fn at(self, phase: f64, step: f64) -> f64 {
        // Half a turn later.
        let later = (phase + 0.5).fract();
        match self {
            Self::Sine => (phase * TAU).sin(),
            Self::Triangle => 1.0 - 4.0 * ((phase + 0.25).fract() - 0.5).abs(),
            Self::Sawtooth => (2.0 * later - 1.0 - corner(later, step)) * HEADROOM,
            Self::Square => {
                let level = if phase < 0.5 { 1.0 } else { -1.0 };
                (level + corner(phase, step) - corner(later, step)) * HEADROOM
            }
        }
    }
}

/// What rounds off a jump at phase 0 (a "polyBLEP"). A bare jump would alias: it holds
/// frequencies the sample rate cannot carry, and those come back as other tones.
fn corner(phase: f64, step: f64) -> f64 {
    if phase < step {
        let x = phase / step;
        2.0 * x - x * x - 1.0
    } else if phase > 1.0 - step {
        let x = (phase - 1.0) / step;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

/// The frequency of a MIDI note in hertz.
pub fn frequency(note: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(note) - 69.0) / 12.0)
}

/// How far to go towards a target with each sample to get most of the way in `seconds`.
fn approach(seconds: f64, rate: f64) -> f64 {
    1.0 - (-1.0 / (seconds * rate)).exp()
}

/// A note as it is played. Times are in seconds on the engine's own clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// Tells it from the others when it ends.
    pub id: u64,
    pub pitch: u8,
    pub velocity: f64,
    pub wave: Wave,
    pub envelope: EnvelopeShape,
    pub at: f64,
}

struct Voice {
    note: Note,
    phase: f64,
    step: f64,
    level: f64,
    /// When the key came up.
    end: Option<f64>,
    decay: f64,
    release: f64,
}

/// How loud a key struck at full velocity is. Several at once need room.
const LOUDEST: f64 = 0.6;

impl Voice {
    fn new(note: Note, rate: f64) -> Self {
        let EnvelopeShape { decay, release, .. } = note.envelope;
        Self {
            note,
            phase: 0.0,
            step: frequency(note.pitch) / rate,
            level: 0.0,
            end: None,
            decay: approach((decay / 3.0).max(0.001), rate),
            release: approach((release / 4.0).max(0.003), rate),
        }
    }

    fn is_over(&self, now: f64) -> bool {
        let tail = self.note.envelope.release * 1.5 + 0.05;
        self.end.is_some_and(|end| now >= end + tail)
    }

    /// Up in a line, and from there in curves: down to the sustained level, and at the end to
    /// silence.
    fn next(&mut self, now: f64) -> f64 {
        let Note { at, envelope, .. } = self.note;
        if now < at {
            return 0.0;
        }
        let peak = self.note.velocity * LOUDEST;
        let attack = envelope.attack.max(0.002);
        if self.end.is_some_and(|end| now >= end) {
            self.level -= self.level * self.release;
        } else if now < at + attack {
            self.level = peak * (now - at) / attack;
        } else {
            self.level += (peak * envelope.sustain - self.level) * self.decay;
        }
        let sound = self.note.wave.at(self.phase, self.step) * self.level;
        self.phase = (self.phase + self.step).fract();
        sound
    }
}

/// A setting that glides to where it is turned, because a jump would click.
struct Glide {
    value: f64,
    target: f64,
    pace: f64,
}

impl Glide {
    fn new(value: f64, rate: f64) -> Self {
        Self {
            value,
            target: value,
            pace: approach(0.01, rate),
        }
    }

    /// Move by one sample. Returns whether the value changed.
    fn advance(&mut self) -> bool {
        let left = self.target - self.value;
        if left == 0.0 {
            return false;
        }
        if left.abs() < 1e-6 * self.target.abs().max(1.0) {
            self.value = self.target;
        } else {
            self.value += left * self.pace;
        }
        true
    }
}

/// A resonant low-pass filter of the second order.
#[derive(Default)]
struct LowPass {
    /// The coefficients of the input, and of the output.
    b: [f64; 3],
    a: [f64; 2],
    memory: [f64; 2],
}

impl LowPass {
    /// Set the cutoff in hertz, and the resonance in decibels, as Web Audio has it.
    fn tune(&mut self, cutoff: f64, resonance: f64, rate: f64) {
        let turn = TAU * (cutoff / rate).clamp(0.0, 0.499);
        let alpha = turn.sin() / (2.0 * decibels(resonance));
        let (cosine, whole) = (turn.cos(), 1.0 + alpha);
        let side = (1.0 - cosine) / 2.0 / whole;
        self.b = [side, 2.0 * side, side];
        self.a = [-2.0 * cosine / whole, (1.0 - alpha) / whole];
    }

    fn next(&mut self, input: f64) -> f64 {
        let ([b0, b1, b2], [a1, a2]) = (self.b, self.a);
        let output = b0 * input + self.memory[0];
        self.memory = [
            b1 * input - a1 * output + self.memory[1],
            b2 * input - a2 * output,
        ];
        output
    }
}

/// The factor that a number of decibels stands for.
fn decibels(decibels: f64) -> f64 {
    10.0_f64.powf(decibels / 20.0)
}

fn in_decibels(level: f64) -> f64 {
    20.0 * level.log10()
}

/// Keeps chords from clipping. It works like the `DynamicsCompressor` of a browser, with the
/// settings that one starts with.
struct Compressor {
    rate: f64,
    /// How sharply the curve bends in the knee.
    bend: f64,
    makeup: f64,
    /// The gain that the last few samples ask for.
    wanted: f64,
    /// The gain on its way there, and how far off it has been, in decibels.
    gain: f64,
    furthest: f64,
    /// The last few milliseconds. The gain is down before the peak that needs it gets here.
    ahead: Box<[f64]>,
    place: usize,
}

const THRESHOLD: f64 = -24.0;
const KNEE: f64 = 30.0;
const RATIO: f64 = 12.0;

/// How long the gain takes to come down, in seconds.
const ATTACK: f64 = 0.003;

/// How long it takes to go up by five decibels, when it is 12, 8, 4 and 0 decibels too low. The
/// closer it is, the more it takes its time.
const RELEASE: [f64; 4] = [0.0225, 0.04, 0.105, 0.245];

impl Compressor {
    fn new(rate: f64) -> Self {
        let bend = bend();
        Self {
            rate,
            bend,
            makeup: squeeze(1.0, bend).recip().powf(0.6),
            wanted: 1.0,
            gain: 1.0,
            furthest: 0.0,
            ahead: vec![0.0; (rate * 0.006) as usize + 1].into(),
            place: 0,
        }
    }

    fn next(&mut self, input: f64) -> f64 {
        self.listen(input.abs());
        // Browsers bend the gain a little as it settles.
        self.approach(self.wanted.asin() / FRAC_PI_2);
        let delayed = std::mem::replace(&mut self.ahead[self.place], input);
        self.place = (self.place + 1) % self.ahead.len();
        delayed * self.makeup * (FRAC_PI_2 * self.gain).sin()
    }

    /// Hear a peak at once, and forget it within a few milliseconds.
    fn listen(&mut self, level: f64) {
        let wanted = if level < 1e-4 {
            1.0
        } else {
            (squeeze(level, self.bend) / level).min(1.0)
        };
        if wanted < self.wanted {
            self.wanted = wanted;
        } else {
            let distance = (-in_decibels(wanted)).max(2.0);
            let pace = decibels(distance / (0.0025 * self.rate)) - 1.0;
            self.wanted = (self.wanted + (wanted - self.wanted) * pace).min(1.0);
        }
    }

    fn approach(&mut self, target: f64) {
        let above = in_decibels(self.gain / target);
        if above < 0.0 {
            self.furthest = 0.0;
            let place = (above.max(-12.0) + 12.0) / 4.0;
            let index = (place as usize).min(RELEASE.len() - 2);
            let [near, far] = [RELEASE[index], RELEASE[index + 1]];
            let seconds = near + (far - near) * (place - index as f64);
            self.gain = (self.gain * decibels(5.0 / (seconds * self.rate))).min(1.0);
        } else {
            self.furthest = self.furthest.max(above).max(0.5);
            let left = (0.25 / self.furthest).powf(1.0 / (ATTACK * self.rate));
            self.gain += (target - self.gain) * (1.0 - left);
        }
    }
}

/// The curve in the knee: level with the input up to the threshold, and flatter from there.
fn knee(level: f64, bend: f64) -> f64 {
    let threshold = decibels(THRESHOLD);
    if level < threshold {
        return level;
    }
    threshold + (1.0 - (-bend * (level - threshold)).exp()) / bend
}

/// The level that `level` comes out with.
fn squeeze(level: f64, bend: f64) -> f64 {
    let end = THRESHOLD + KNEE;
    if level < decibels(end) {
        return knee(level, bend);
    }
    let above = (in_decibels(level) - end) / RATIO;
    decibels(in_decibels(knee(decibels(end), bend)) + above)
}

/// Find the bend with which the knee ends as steep as the line after it.
fn bend() -> f64 {
    let end = decibels(THRESHOLD + KNEE);
    let near = end * 1.001;
    let (mut low, mut high) = (0.1_f64, 10_000.0_f64);
    for _ in 0..30 {
        let bend = (low * high).sqrt();
        let rise = in_decibels(knee(near, bend)) - in_decibels(knee(end, bend));
        if rise / in_decibels(1.001) < RATIO.recip() {
            high = bend;
        } else {
            low = bend;
        }
    }
    (low * high).sqrt()
}

/// The knobs that all notes share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// In hertz.
    pub cutoff: f64,
    /// From 0 to 100.
    pub resonance: f64,
    /// From 0 to 100.
    pub volume: f64,
}

/// What a player asks of the engine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Tune(Tuning),
    Start(Note),
    /// Let the note with this id fade from the given time on.
    End(u64, f64),
}

/// More notes than this at once cut off the oldest.
const VOICES: usize = 64;

pub struct Engine {
    rate: f64,
    /// Samples made so far. This is the clock.
    samples: u64,
    voices: Box<[Option<Voice>]>,
    cutoff: Glide,
    resonance: Glide,
    volume: Glide,
    filter: LowPass,
    compressor: Compressor,
}

impl Engine {
    /// An engine that makes `rate` samples a second.
    pub fn new(rate: f64, tuning: Tuning) -> Self {
        let [cutoff, resonance, volume] = settings(tuning).map(|value| Glide::new(value, rate));
        let mut filter = LowPass::default();
        filter.tune(cutoff.value, resonance.value, rate);
        Self {
            rate,
            samples: 0,
            voices: (0..VOICES).map(|_| None).collect(),
            cutoff,
            resonance,
            volume,
            filter,
            compressor: Compressor::new(rate),
        }
    }

    /// Seconds of sound made so far.
    pub fn time(&self) -> f64 {
        self.samples as f64 / self.rate
    }

    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Tune(tuning) => {
                let [cutoff, resonance, volume] = settings(tuning);
                self.cutoff.target = cutoff;
                self.resonance.target = resonance;
                self.volume.target = volume;
            }
            Command::Start(note) => {
                let age = |voice: &Option<Voice>| voice.as_ref().map(|voice| voice.note.id);
                // An empty place comes before the oldest note.
                if let Some(place) = self.voices.iter_mut().min_by_key(|voice| age(voice)) {
                    *place = Some(Voice::new(note, self.rate));
                }
            }
            Command::End(id, at) => {
                let mut voices = self.voices.iter_mut().flatten();
                if let Some(voice) = voices.find(|voice| voice.note.id == id) {
                    voice.end = Some(at);
                }
            }
        }
    }

    /// Make the next sample, which stays close to the range from -1 to 1.
    pub fn sample(&mut self) -> f32 {
        let now = self.time();
        self.samples += 1;
        let mut sound = 0.0;
        for place in &mut self.voices {
            if place.as_ref().is_some_and(|voice| voice.is_over(now)) {
                *place = None;
            }
            if let Some(voice) = place {
                sound += voice.next(now);
            }
        }
        // Both have to move, so this is not a lazy "or".
        if self.cutoff.advance() | self.resonance.advance() {
            let (cutoff, resonance) = (self.cutoff.value, self.resonance.value);
            self.filter.tune(cutoff, resonance, self.rate);
        }
        self.volume.advance();
        let sound = self.filter.next(sound) * self.volume.value;
        self.compressor.next(sound) as f32
    }
}

/// The cutoff, the resonance in decibels, and the gain.
fn settings(tuning: Tuning) -> [f64; 3] {
    // Ears hear loudness in ratios, so the volume is squared.
    let gain = (tuning.volume / 100.0).powi(2) * 2.0;
    [tuning.cutoff, tuning.resonance / 5.0, gain]
}
