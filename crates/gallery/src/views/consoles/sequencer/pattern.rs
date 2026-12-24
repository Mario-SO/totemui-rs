//! The synth behind the third console: its pattern, its envelopes and the wave they shape.

use totemui::{Playback, StepPattern, TransportCommand};

use crate::views::consoles::motion::{noise, round};

pub const STEPS: usize = 16;
pub const VOICES: usize = 5;

const SEED: [&str; VOICES] = [
    "1000100010001010",
    "0000100000001000",
    "1010101110101011",
    "1001001000100100",
    "0000001000010010",
];

#[derive(Clone, Debug)]
pub struct Sequencer {
    pub pattern: StepPattern,
    pub playback: Playback,
    /// In seconds from the start of the pattern.
    pub position: f64,
    pub bpm: f64,
    pub swing: f64,
    pub octave: f64,
    pub cutoff: f64,
    pub resonance: f64,
    pub drive: f64,
    pub lfo: f64,
    pub decay: f64,
    pub levels: [f64; VOICES],
    pub sync: bool,
    pub bypass: bool,
    pub arp: bool,
    pub rec: bool,
    /// How loud each voice still is, from 0 to 1.
    pub envelopes: [f64; VOICES],
    /// The step that sounded last.
    last: Option<usize>,
    phase: f64,
}

/// Where the playhead is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    /// The length of a step in seconds.
    pub step_length: f64,
    pub duration: f64,
    pub step: usize,
    /// In steps.
    pub progress: f64,
}

impl Default for Sequencer {
    fn default() -> Self {
        Self {
            pattern: SEED
                .iter()
                .map(|row| row.bytes().map(|cell| cell == b'1').collect())
                .collect(),
            playback: Playback::Playing,
            position: 0.0,
            bpm: 124.0,
            swing: 12.0,
            octave: 0.0,
            cutoff: 62.0,
            resonance: 34.0,
            drive: 28.0,
            lfo: 40.0,
            decay: 45.0,
            levels: [82.0, 64.0, 48.0, 76.0, 58.0],
            sync: true,
            bypass: false,
            arp: false,
            rec: false,
            envelopes: [0.0; VOICES],
            last: None,
            phase: 0.0,
        }
    }
}

impl Sequencer {
    pub fn playing(&self) -> bool {
        self.playback == Playback::Playing
    }

    pub fn timing(&self) -> Timing {
        let step_length = 15.0 / self.bpm;
        let progress = self.position / step_length;
        Timing {
            step_length,
            duration: step_length * STEPS as f64,
            step: (progress + 1e-6).floor() as usize % STEPS,
            progress,
        }
    }

    /// Let `dt` seconds pass while it plays.
    pub fn advance(&mut self, dt: f64) {
        self.phase += dt;
        self.position = (self.position + dt) % self.timing().duration;
        let Timing { step, progress, .. } = self.timing();
        // Odd steps sound a little late.
        let due = step.is_multiple_of(2) || progress - step as f64 - self.swing / 200.0 > 0.0;
        if self.last != Some(step) && due {
            self.last = Some(step);
            if self.arp && step.is_multiple_of(2) {
                self.pattern[4][(step + 3) % STEPS] = noise(step as f64, self.phase) > 0.45;
            }
            for (envelope, row) in self.envelopes.iter_mut().zip(&self.pattern) {
                if row[step] {
                    *envelope = 1.0;
                }
            }
        }
        let fall = 0.02f64.powf(dt / (0.05 + self.decay / 160.0));
        for envelope in &mut self.envelopes {
            *envelope *= fall;
        }
    }

    pub fn command(&mut self, command: TransportCommand) {
        let Timing {
            step_length,
            duration,
            ..
        } = self.timing();
        let mut skip = |steps: f64| {
            let position = self.position + steps * step_length;
            self.position = position.clamp(0.0, duration - 0.001);
        };
        match command {
            TransportCommand::Play => self.playback = Playback::Playing,
            TransportCommand::Pause => self.playback = Playback::Paused,
            TransportCommand::Stop => {
                self.playback = Playback::Stopped;
                self.position = 0.0;
                self.last = None;
            }
            TransportCommand::Forward => skip(4.0),
            TransportCommand::Back => skip(-4.0),
        }
    }

    /// Sound a voice, and write it into the pattern while recording.
    pub fn hit(&mut self, voice: usize) {
        self.envelopes[voice] = 1.0;
        if !self.rec {
            return;
        }
        let Timing { step, progress, .. } = self.timing();
        let step = if self.sync {
            step
        } else {
            round(progress) as usize % STEPS
        };
        let cell = &mut self.pattern[voice][step];
        *cell = !*cell;
    }

    /// The level of each voice.
    pub fn channels(&self) -> [f64; VOICES] {
        std::array::from_fn(|voice| round(self.envelopes[voice] * self.levels[voice]))
    }

    /// The levels of the left and the right output.
    pub fn outputs(&self) -> (f64, f64) {
        let channels = self.channels();
        let mix = |shares: [f64; VOICES]| {
            let sum: f64 = channels
                .iter()
                .zip(shares)
                .map(|(c, share)| c * share)
                .sum();
            round(sum).min(100.0)
        };
        (
            mix([0.8, 0.6, 0.3, 0.7, 0.4]),
            mix([0.8, 0.5, 0.6, 0.5, 0.7]),
        )
    }

    /// The filtered wave.
    pub fn waveform(&self) -> Vec<f64> {
        let wobble = (self.phase * (0.5 + self.lfo / 20.0)).sin() * self.lfo / 200.0;
        let ratio = self.octave.exp2();
        let filter = (self.cutoff / 100.0 * (1.0 + wobble)).min(0.95);
        let gain = 0.4 + self.envelopes[3] * 0.6 + self.envelopes[4] * 0.4;
        let (mut y, mut v) = (0.0, 0.0);
        let sample = |index: u8| {
            let saw = (f64::from(index) * ratio * 3.0 / 64.0 % 1.0) * 2.0 - 1.0;
            if self.bypass {
                return round(50.0 + saw * 40.0);
            }
            let driven = (saw * (1.0 + self.drive / 12.0)).tanh();
            v = v * (self.resonance / 105.0) + (driven - y) * filter;
            y += v;
            round((50.0 + y * 36.0 * gain).clamp(0.0, 100.0))
        };
        (0..64).map(sample).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_the_steps_that_are_on() {
        let mut synth = Sequencer::default();
        synth.advance(0.01);
        let sounding: Vec<bool> = synth.envelopes.iter().map(|level| *level > 0.0).collect();
        assert_eq!(sounding, [true, false, true, true, false]);
        let before = synth.envelopes[0];
        synth.advance(0.05);
        assert!(synth.envelopes[0] < before);
        let (left, right) = synth.outputs();
        assert!(left > 0.0 && right > 0.0);
    }

    #[test]
    fn swing_delays_odd_steps() {
        let mut synth = Sequencer {
            swing: 60.0,
            ..Sequencer::default()
        };
        synth.pattern[1][1] = true;
        synth.position = synth.timing().step_length;
        synth.last = Some(0);
        synth.advance(0.01);
        assert_eq!(synth.envelopes[1], 0.0);
        synth.advance(0.04);
        assert!(synth.envelopes[1] > 0.0);
    }

    #[test]
    fn repeats_the_pattern() {
        let mut synth = Sequencer::default();
        let duration = synth.timing().duration;
        synth.position = duration - 0.01;
        assert_eq!(synth.timing().step, 15);
        synth.advance(0.02);
        assert!((synth.position - 0.01).abs() < 1e-9);
    }

    #[test]
    fn follows_the_transport() {
        let mut synth = Sequencer::default();
        synth.command(TransportCommand::Forward);
        assert_eq!(synth.timing().step, 4);
        synth.command(TransportCommand::Pause);
        assert!(!synth.playing());
        for _ in 0..5 {
            synth.command(TransportCommand::Forward);
        }
        assert_eq!(synth.timing().step, 15);
        synth.command(TransportCommand::Stop);
        assert_eq!((synth.playback, synth.position), (Playback::Stopped, 0.0));
        synth.command(TransportCommand::Back);
        assert_eq!(synth.position, 0.0);
    }

    #[test]
    fn pads_write_only_while_recording() {
        let mut synth = Sequencer::default();
        synth.hit(0);
        assert!(synth.pattern[0][0]);
        assert_eq!(synth.envelopes[0], 1.0);
        synth.rec = true;
        synth.hit(0);
        assert!(!synth.pattern[0][0]);
        synth.sync = false;
        synth.position = synth.timing().step_length * 0.6;
        synth.hit(1);
        assert!(synth.pattern[1][1]);
    }

    #[test]
    fn the_arpeggio_writes_only_the_lead() {
        let mut synth = Sequencer {
            arp: true,
            ..Sequencer::default()
        };
        for _ in 0..300 {
            synth.advance(1.0 / 15.0);
        }
        let seed = Sequencer::default().pattern;
        assert_eq!(synth.pattern[..4], seed[..4]);
        assert_ne!(synth.pattern[4], seed[4]);
    }

    #[test]
    fn bypassing_the_filter_leaves_a_saw() {
        let mut synth = Sequencer::default();
        let filtered = synth.waveform();
        synth.bypass = true;
        let saw = synth.waveform();
        assert_ne!(filtered, saw);
        assert_eq!((saw.len(), saw[0]), (64, 10.0));
        assert!(filtered.iter().all(|level| (0.0..=100.0).contains(level)));
    }
}
