//! The drum machine behind the landing panel: its pattern, transport and mix.

use totemui::{Interval, LiveState, Playback, TransportCommand};

use crate::views::consoles::motion::round;

pub const STEPS: u32 = 32;
pub const VOICES: usize = 4;
pub const BANKS: [&str; 3] = ["A", "B", "C"];
/// What the pads play, in the order of the lanes.
pub const ACTIONS: [&str; VOICES] = ["KICK", "SNARE", "HAT", "CUE"];

/// Which of the knobs scales the mix, tunes the spectrum and sets the speed.
const MIX: usize = 0;
const PAN: usize = 1;
const RATE: usize = 2;

pub struct Machine {
    /// The steps each voice sounds on.
    pub tracks: [Vec<u32>; VOICES],
    /// The volumes of the voices in each bank.
    mix: [[f64; VOICES]; 3],
    pub bank: usize,
    /// Mix, pan and rate.
    pub knobs: [f64; 3],
    pub looping: bool,
    pub range: Interval,
    pub playhead: f64,
    pub playback: Playback,
    /// How often the levels have moved.
    pub frame: u32,
    /// What happened last.
    pub last: String,
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            tracks: [
                vec![0, 4, 8, 12, 14, 16, 20, 24, 28, 30],
                vec![4, 12, 20, 23, 28],
                (0..16).map(|step| 2 * step + 1).collect(),
                vec![2, 10, 18, 26, 31],
            ],
            mix: [
                [88.0, 46.0, 74.0, 56.0],
                [72.0, 86.0, 30.0, 64.0],
                [30.0, 64.0, 48.0, 90.0],
            ],
            bank: 0,
            knobs: [76.0, 35.0, 62.0],
            looping: true,
            range: Interval::new(8.0, 28.0),
            playhead: 24.0,
            playback: Playback::Playing,
            frame: 0,
            last: "CUE  /  18.00".into(),
        }
    }
}

impl Machine {
    pub fn live(&self) -> LiveState {
        match self.playback {
            Playback::Playing => LiveState::Live,
            Playback::Paused => LiveState::Held,
            Playback::Stopped => LiveState::Offline,
        }
    }

    /// The volumes of the current bank.
    pub fn volumes(&self) -> [f64; VOICES] {
        self.mix[self.bank]
    }

    pub fn set_volume(&mut self, voice: usize, volume: f64) {
        self.mix[self.bank][voice] = volume;
    }

    pub fn events(&self) -> usize {
        self.tracks.iter().map(Vec::len).sum()
    }

    /// How loud each voice is at an `output` in percent.
    pub fn levels(&self, output: f64) -> [f64; VOICES] {
        let volumes = self.volumes();
        std::array::from_fn(|voice| {
            let sway = 0.8 + 0.2 * (voice as f64 * 1.8 + f64::from(self.frame)).sin();
            volumes[voice] * output / 100.0 * sway * (self.knobs[MIX] / 100.0)
        })
    }

    /// The left and the right share of the mix.
    pub fn stereo(&self, output: f64) -> [f64; 2] {
        let mix = self.levels(output).iter().sum::<f64>() / VOICES as f64;
        let pan = self.knobs[PAN];
        [100.0 - pan, pan].map(|share| mix * (share / 50.0).sqrt())
    }

    /// Where the spectrum's cursor is, in megahertz.
    pub fn tuned(&self) -> f64 {
        110.0 + self.knobs[PAN] * 0.32
    }

    /// Ten spectra, newest first.
    pub fn spectra(&self, gain: f64) -> Vec<Vec<f64>> {
        let spectrum = |age: u32| {
            let frame = f64::from(self.frame) - f64::from(age);
            let level = |index: u32| {
                let index = f64::from(index);
                let away = (index - self.knobs[PAN] * 0.8) / 7.0;
                let near = |away: f64| (-away * away).exp();
                let envelope = 0.16 + 0.7 * near(away) + 0.3 * near(away - 4.0);
                gain * envelope * (0.82 + 0.28 * (index * 3.2 + frame * 0.6).sin())
            };
            (0..82).map(level).collect()
        };
        (0..10).map(spectrum).collect()
    }

    /// Go to a time, and stay there.
    pub fn seek(&mut self, to: f64) {
        self.playhead = to.clamp(0.0, f64::from(STEPS));
        self.playback = Playback::Paused;
    }

    pub fn command(&mut self, command: TransportCommand) {
        match command {
            TransportCommand::Play => {
                if self.playhead >= f64::from(STEPS) {
                    self.playhead = 0.0;
                }
                self.playback = Playback::Playing;
            }
            TransportCommand::Stop => {
                self.playhead = 0.0;
                self.playback = Playback::Stopped;
            }
            TransportCommand::Pause => self.seek(self.playhead),
            TransportCommand::Back => self.seek(self.playhead - 1.0),
            TransportCommand::Forward => self.seek(self.playhead + 1.0),
        }
    }

    /// Let time pass while it plays.
    pub fn advance(&mut self, ms: f64) {
        let next = self.playhead + ms * (self.knobs[RATE] + 1.0) / 32_000.0;
        let Interval { start, end } = self.range;
        if self.looping && next < start {
            self.playhead = start;
        } else if self.looping && next >= end {
            self.playhead = start + (next - end) % (end - start);
        } else if next >= f64::from(STEPS) {
            self.seek(f64::from(STEPS));
        } else {
            self.playhead = next;
        }
    }

    /// Strike a pad: put its voice on the nearest step, or take it off.
    pub fn hit(&mut self, voice: usize) {
        let step = round(self.playhead) as u32 % STEPS;
        let track = &mut self.tracks[voice];
        let sign = if track.contains(&step) {
            track.retain(|at| *at != step);
            '−'
        } else {
            track.push(step);
            '+'
        };
        self.last = format!("{}  {sign}  {step:02}", ACTIONS[voice]);
        if self.playback != Playback::Playing {
            self.playhead = f64::from((step + 1) % STEPS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_around_its_loop() {
        let mut machine = Machine::default();
        machine.advance(1000.0);
        assert_eq!(machine.playhead, 24.0 + 63.0 / 32.0);
        machine.advance(1100.0);
        assert!((8.0..9.0).contains(&machine.playhead));
        machine.playhead = 2.0;
        machine.advance(10.0);
        assert_eq!(machine.playhead, 8.0);
    }

    #[test]
    fn stops_at_the_end_without_a_loop() {
        let mut machine = Machine {
            looping: false,
            playhead: 31.9,
            ..Machine::default()
        };
        machine.advance(1000.0);
        assert_eq!(machine.playhead, 32.0);
        assert_eq!(machine.playback, Playback::Paused);
        machine.command(TransportCommand::Play);
        assert_eq!(machine.playhead, 0.0);
        machine.command(TransportCommand::Back);
        assert_eq!((machine.playhead, machine.live()), (0.0, LiveState::Held));
        machine.command(TransportCommand::Forward);
        assert_eq!(machine.playhead, 1.0);
        machine.command(TransportCommand::Stop);
        assert_eq!(machine.live(), LiveState::Offline);
    }

    #[test]
    fn pads_write_and_erase_steps() {
        let mut machine = Machine::default();
        let events = machine.events();
        machine.hit(1);
        assert_eq!(machine.last, "SNARE  +  24");
        assert_eq!((machine.events(), machine.playhead), (events + 1, 24.0));
        machine.command(TransportCommand::Pause);
        machine.hit(1);
        assert_eq!(machine.last, "SNARE  −  24");
        assert_eq!((machine.events(), machine.playhead), (events, 25.0));
    }

    #[test]
    fn banks_keep_their_own_volumes() {
        let mut machine = Machine::default();
        machine.set_volume(0, 10.0);
        machine.bank = 1;
        assert_eq!(machine.volumes()[0], 72.0);
        machine.bank = 0;
        assert_eq!(machine.volumes()[0], 10.0);
    }

    #[test]
    fn knobs_shape_the_levels_and_the_spectrum() {
        let mut machine = Machine::default();
        let [left, right] = machine.stereo(92.0);
        assert!(left > right);
        assert!((machine.tuned() - 121.2).abs() < 1e-9);
        let spectra = machine.spectra(70.0);
        assert_eq!((spectra.len(), spectra[0].len()), (10, 82));
        machine.frame += 1;
        assert_eq!(machine.spectra(70.0)[1], spectra[0]);
        machine.knobs[0] = 0.0;
        assert_eq!(machine.levels(92.0), [0.0; VOICES]);
    }
}
