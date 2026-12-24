//! The receiver behind the first console: emitters, what it hears of them, and what it logs.

use gpui::SharedString;
use totemui::{BlipKind, Interval, LaneEvent, LogLevel, MarkerShape, Tone};

use crate::views::consoles::motion::{noise, round};

/// How many slices of the band the receiver sees at once, and how wide each is in megahertz.
pub const BINS: usize = 64;
const BIN_MHZ: f64 = 0.02;
/// How many seconds of events the lanes show.
pub const SPAN: f64 = 20.0;
const FALL_ROWS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Am,
    Fm,
    Ssb,
    Psk,
    Cw,
}

impl Mode {
    pub const ALL: [Self; 5] = [Self::Am, Self::Fm, Self::Ssb, Self::Psk, Self::Cw];

    pub fn name(self) -> &'static str {
        match self {
            Self::Am => "AM",
            Self::Fm => "FM",
            Self::Ssb => "SSB",
            Self::Psk => "PSK",
            Self::Cw => "CW",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
    }

    /// Its mark on the scope.
    pub fn kind(self) -> BlipKind {
        match self {
            Self::Am => BlipKind::Dot,
            Self::Fm => BlipKind::Diamond,
            Self::Ssb => BlipKind::Cross,
            Self::Psk => BlipKind::Plus,
            Self::Cw => BlipKind::Tick,
        }
    }
}

/// Something that transmits, `on` seconds out of every `period`.
#[derive(Clone, Debug, PartialEq)]
pub struct Emitter {
    pub id: SharedString,
    pub mhz: f64,
    pub mode: Mode,
    width: f64,
    power: f64,
    period: f64,
    on: f64,
    phase: f64,
    pub bearing: f64,
    pub range: f64,
    /// When an injected one ends.
    until: Option<f64>,
}

impl Emitter {
    fn transmits(&self, t: f64) -> bool {
        match self.until {
            Some(until) => t < until,
            None => (t + self.phase) % self.period < self.on,
        }
    }

    fn bin(&self, tuned: f64) -> f64 {
        (self.mhz - tuned) / BIN_MHZ + BINS as f64 / 2.0
    }
}

#[rustfmt::skip]
const FIXED: [(&str, f64, Mode, [f64; 7]); 6] = [
    // Width, power, period, on, phase, bearing and range.
    ("A1", 433.92, Mode::Fm, [1.8, 84.0, 5.0, 3.4, 0.0, 38.0, 44.0]),
    ("B2", 434.15, Mode::Psk, [0.9, 66.0, 2.2, 1.2, 0.7, 122.0, 30.0]),
    ("C3", 433.6, Mode::Cw, [0.5, 54.0, 1.3, 0.5, 0.2, 212.0, 52.0]),
    ("D4", 434.38, Mode::Am, [2.4, 72.0, 7.0, 6.0, 2.0, 300.0, 22.0]),
    ("E5", 433.36, Mode::Ssb, [1.2, 58.0, 4.0, 2.6, 1.0, 255.0, 38.0]),
    ("F6", 435.05, Mode::Psk, [0.8, 70.0, 3.1, 2.4, 1.6, 160.0, 56.0]),
];

fn fixed() -> impl Iterator<Item = Emitter> {
    FIXED.into_iter().map(|(id, mhz, mode, numbers)| {
        let [width, power, period, on, phase, bearing, range] = numbers;
        Emitter {
            id: id.into(),
            mhz,
            mode,
            width,
            power,
            period,
            on,
            phase,
            bearing,
            range,
            until: None,
        }
    })
}

/// A row of the event lanes, and the source of a line in the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Burst,
    Packet,
    Sync,
    Error,
}

impl Lane {
    pub const ALL: [Self; 4] = [Self::Burst, Self::Packet, Self::Sync, Self::Error];

    pub fn name(self) -> &'static str {
        match self {
            Self::Burst => "BST",
            Self::Packet => "PKT",
            Self::Sync => "SYN",
            Self::Error => "ERR",
        }
    }

    fn level(self) -> LogLevel {
        match self {
            Self::Burst => LogLevel::Info,
            Self::Packet => LogLevel::Good,
            Self::Sync => LogLevel::Warn,
            Self::Error => LogLevel::Error,
        }
    }
}

/// A line of the log.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: usize,
    pub time: f64,
    pub source: &'static str,
    pub text: String,
    pub level: LogLevel,
}

/// The settings of the receiver, and what it has heard so far.
#[derive(Clone, Debug)]
pub struct Receiver {
    pub t: f64,
    pub coarse: f64,
    pub fine: f64,
    pub gain: f64,
    pub squelch: f64,
    pub intermediate: f64,
    pub radio: f64,
    pub passband: Interval,
    pub mode: Mode,
    pub agc: bool,
    pub notch: bool,
    pub gate: bool,
    pub lock: bool,
    pub capturing: bool,
    pub capture_start: f64,
    pub decoded: u32,
    pub baseline: f64,
    pub reply: String,
    injected: Vec<Emitter>,
    /// Recent signal strength, oldest first.
    pub history: Vec<f64>,
    lanes: [Vec<LaneEvent>; 4],
    was_open: bool,
    next_packet: f64,
    last_capture: Vec<LaneEvent>,
    pub peaks: Vec<f64>,
    /// Recent spectra, newest first.
    pub fall: Vec<Vec<f64>>,
    pub entries: Vec<Entry>,
}

/// What the receiver works out from its settings at one instant.
#[derive(Clone, Debug)]
pub struct Reception {
    /// The middle of the band, in megahertz.
    pub tuned: f64,
    frame: f64,
    pub emitters: Vec<Emitter>,
    /// Which of the emitters transmit.
    pub active: Vec<bool>,
    pub spectrum: Vec<f64>,
    /// The middle of the passband, in bins.
    pub center: f64,
    pub rssi: f64,
    pub target: Option<Emitter>,
    pub snr: f64,
    pub open: bool,
}

impl Reception {
    /// The frequency of a bin.
    pub fn at(&self, bin: f64) -> f64 {
        self.tuned + (bin - BINS as f64 / 2.0) * BIN_MHZ
    }

    /// How far the target is from the middle of the passband, in kilohertz.
    pub fn drift(&self) -> f64 {
        let target = self.target.as_ref();
        target.map_or(0.0, |target| {
            round((self.at(self.center) - target.mhz) * 1000.0)
        })
    }

    /// The bit error rate while listening in `mode`, as it is written on the tag.
    pub fn error_rate(&self, mode: Mode) -> String {
        let rate = match &self.target {
            Some(target) if self.open && target.mode == mode => 10f64.powf(-self.snr / 9.0),
            Some(_) if self.open => 0.08,
            _ => 0.5,
        };
        if rate >= 0.1 {
            format!("{rate:.2}")
        } else {
            format!("{rate:.0e}").to_uppercase()
        }
    }
}

impl Default for Receiver {
    /// Opens on a full waterfall, for people who keep motion off.
    fn default() -> Self {
        let mut receiver = Self::blank();
        let past = |row: usize| {
            let t = 2.0 - row as f64 / 7.5;
            Self {
                t,
                ..receiver.clone()
            }
            .receive()
            .spectrum
        };
        receiver.fall = (0..FALL_ROWS).map(past).collect();
        let highest = |bin| {
            let rows = receiver.fall.iter();
            rows.map(|row: &Vec<f64>| row[bin]).fold(0.0, f64::max)
        };
        receiver.peaks = (0..BINS).map(highest).collect();
        receiver
    }
}

impl Receiver {
    fn blank() -> Self {
        let entry = |id, text: &str, level| Entry {
            id,
            time: 0.0,
            source: Lane::Sync.name(),
            text: text.into(),
            level,
        };
        let sync = LaneEvent::new(0.0, MarkerShape::Diamond).tone(Tone::Blue);
        Self {
            t: 0.0,
            coarse: 49.0,
            fine: 50.0,
            gain: 68.0,
            squelch: 42.0,
            intermediate: 56.0,
            radio: 72.0,
            passband: Interval::new(27.0, 37.0),
            mode: Mode::Fm,
            agc: true,
            notch: false,
            gate: true,
            lock: false,
            capturing: true,
            capture_start: 0.0,
            decoded: 0,
            baseline: 48.0,
            reply: "READY".into(),
            injected: Vec::new(),
            history: (0..48)
                .map(|i| round(30.0 + 14.0 * noise(f64::from(i), 0.0)))
                .collect(),
            lanes: [vec![], vec![], vec![sync], vec![]],
            was_open: false,
            next_packet: 0.0,
            last_capture: Vec::new(),
            peaks: Vec::new(),
            fall: Vec::new(),
            entries: vec![
                entry(0, "RX 01 UP", LogLevel::Good),
                entry(1, "CAPTURE ARMED", LogLevel::Info),
            ],
        }
    }

    pub fn lane(&self, lane: Lane) -> &[LaneEvent] {
        &self.lanes[lane as usize]
    }

    /// The width of the passband in kilohertz.
    pub fn bandwidth(&self) -> f64 {
        round((self.passband.end - self.passband.start) * BIN_MHZ * 1000.0)
    }

    pub fn receive(&self) -> Reception {
        let tuned = 430.0 + self.coarse * 0.08 + (self.fine - 50.0) * 0.002;
        let frame = (self.t * 15.0).floor();
        let emitters: Vec<Emitter> = fixed().chain(self.injected.iter().cloned()).collect();
        let active: Vec<bool> = emitters.iter().map(|e| e.transmits(self.t)).collect();
        let heard = || emitters.iter().zip(&active).filter(|(_, on)| **on);
        let floor = 5.0 + self.radio * 0.12;
        let half = BINS as f64 / 2.0;
        let mut levels: Vec<f64> = (0..BINS)
            .map(|bin| {
                let bin = bin as f64;
                let mhz = tuned + (bin - half) * BIN_MHZ;
                let hiss = floor * (0.6 + 0.8 * noise(bin, frame));
                heard().fold(hiss, |level, (e, _)| {
                    let away = (mhz - e.mhz) / (e.width * BIN_MHZ);
                    let power = e.power * (0.35 + self.radio / 110.0);
                    level + power * (-away * away).exp() * (self.gain / 68.0)
                })
            })
            .collect();

        let Interval { start, end } = self.passband;
        let inside = |bin: usize| (start..=end).contains(&(bin as f64));
        if self.notch {
            let mut strongest: Option<usize> = None;
            for bin in (0..BINS).filter(|&bin| !inside(bin)) {
                if strongest.is_none_or(|strongest| levels[bin] > levels[strongest]) {
                    strongest = Some(bin);
                }
            }
            if let Some(strongest) = strongest {
                for (bin, level) in levels.iter_mut().enumerate() {
                    if bin.abs_diff(strongest) <= 2 {
                        *level = level.min(floor);
                    }
                }
            }
        }
        let highest = |levels: &[f64]| {
            let passed = levels.iter().enumerate().filter(|(bin, _)| inside(*bin));
            passed.map(|(_, level)| *level).fold(0.0, f64::max)
        };
        let peak = highest(&levels);
        let scale = if self.agc && peak > 70.0 {
            70.0 / peak
        } else {
            1.0
        };
        let spectrum: Vec<f64> = levels.iter().map(|l| (l * scale).min(100.0)).collect();
        let center = (start + end) / 2.0;
        let rssi = round(highest(&spectrum) * (0.6 + self.intermediate / 125.0)).min(100.0);
        let away = |e: &Emitter| (e.bin(tuned) - center).abs();
        let target = heard()
            .map(|(e, _)| e)
            .filter(|e| (start - 1.0..=end + 1.0).contains(&e.bin(tuned)))
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .cloned();
        Reception {
            tuned,
            frame,
            active,
            emitters,
            spectrum,
            center,
            rssi,
            target,
            snr: round(rssi - floor).max(0.0),
            open: !self.gate || rssi >= self.squelch,
        }
    }

    fn log(&mut self, lane: Lane, shape: MarkerShape, tone: Tone, text: impl Into<String>) {
        let event = LaneEvent::new(self.t, shape).tone(tone);
        let events = &mut self.lanes[lane as usize];
        events.retain(|event| event.time > self.t - SPAN);
        events.push(event);
        if self.capturing {
            keep_last(&mut self.last_capture, 11);
            self.last_capture.push(event);
        }
        let id = self.entries.last().map_or(0, |entry| entry.id) + 1;
        keep_last(&mut self.entries, 39);
        self.entries.push(Entry {
            id,
            time: self.t,
            source: lane.name(),
            text: text.into(),
            level: lane.level(),
        });
    }

    /// Let `dt` seconds pass.
    pub fn advance(&mut self, dt: f64) {
        self.t += dt;
        let t = self.t;
        self.injected
            .retain(|e| e.until.is_some_and(|until| until > t));
        let Reception {
            rssi,
            open,
            target,
            frame,
            spectrum,
            ..
        } = self.receive();
        self.peaks.resize(BINS, 0.0);
        for (peak, level) in self.peaks.iter_mut().zip(&spectrum) {
            *peak = level.max(*peak - 24.0 * dt);
        }
        if frame % 2.0 == 0.0 {
            self.fall.truncate(FALL_ROWS - 1);
            self.fall.insert(0, spectrum);
        }
        self.history.remove(0);
        self.history.push(rssi);
        if open && !self.was_open {
            let text = format!("OPEN {rssi} DB");
            self.log(Lane::Burst, MarkerShape::Square, Tone::Red, text);
        }
        self.was_open = open;
        if let Some(target) = target
            && open
            && t >= self.next_packet
        {
            self.next_packet = t + 0.6 + 1.2 * noise(frame, 0.0);
            let Emitter { id, mode, mhz, .. } = &target;
            let name = mode.name();
            if *mode == self.mode {
                self.decoded = (self.decoded + 1) % 1000;
                let text = format!("{id} {name} {mhz:.3}");
                self.log(Lane::Packet, MarkerShape::Tick, Tone::Green, text);
            } else {
                let text = format!("{id} IS {name}");
                self.log(Lane::Error, MarkerShape::Cross, Tone::Red, text);
            }
        }
    }

    /// Start or hold the capture.
    pub fn capture(&mut self) {
        self.baseline = self.receive().rssi;
        self.capturing = !self.capturing;
        let (tone, text) = if self.capturing {
            self.capture_start = self.t;
            self.last_capture.clear();
            (Tone::Blue, "CAPTURE ON")
        } else {
            (Tone::Pink, "CAPTURE HELD")
        };
        self.log(Lane::Sync, MarkerShape::Diamond, tone, text);
    }

    /// Decode a packet of the target, if the receiver is set to its mode.
    pub fn decode(&mut self) {
        let Reception { target, open, .. } = self.receive();
        let (tick, cross) = (MarkerShape::Tick, MarkerShape::Cross);
        match target {
            Some(target) if target.mode == self.mode && open => {
                self.decoded += 1;
                let text = format!("{} DECODED", target.id);
                self.log(Lane::Packet, tick, Tone::Green, text);
            }
            Some(target) => {
                let text = format!("{} IS {}", target.id, target.mode.name());
                self.log(Lane::Error, cross, Tone::Red, text);
            }
            None => self.log(Lane::Error, cross, Tone::Red, "NO SIGNAL"),
        }
    }

    /// Transmit in the middle of the passband for four seconds.
    pub fn inject(&mut self) {
        let reception = self.receive();
        // Count up from the newest signal. Ids stay unique while older ones expire.
        let newest = self.injected.last();
        let last = newest.and_then(|e| e.id[1..].parse::<u32>().ok());
        let id = format!("X{}", last.unwrap_or(6) + 1);
        let text = format!("{id} INJECTED");
        keep_last(&mut self.injected, 2);
        self.injected.push(Emitter {
            id: id.into(),
            mhz: reception.at(reception.center),
            mode: self.mode,
            width: 1.0,
            power: 92.0,
            period: 1.0,
            on: 1.0,
            phase: 0.0,
            bearing: round(noise(self.t, 0.0) * 360.0),
            range: 18.0,
            until: Some(self.t + 4.0),
        });
        self.log(Lane::Burst, MarkerShape::Plus, Tone::Pink, text);
    }

    /// Play the last four events of the capture again.
    pub fn replay(&mut self) {
        let from = self.last_capture.len().saturating_sub(4);
        let last = self.last_capture[from..].iter();
        let shapes: Vec<MarkerShape> = last.map(|event| event.shape).collect();
        for shape in shapes {
            let lane = if shape == MarkerShape::Tick {
                Lane::Packet
            } else {
                Lane::Burst
            };
            self.log(lane, shape, Tone::Blue, "REPLAY");
        }
        self.log(Lane::Sync, MarkerShape::Square, Tone::Blue, "REPLAY DONE");
    }

    pub fn set_lock(&mut self, lock: bool) {
        self.baseline = self.receive().rssi;
        self.lock = lock;
        let (tone, text) = if lock {
            (Tone::Pink, "LOCKED")
        } else {
            (Tone::Blue, "UNLOCKED")
        };
        self.log(Lane::Sync, MarkerShape::Diamond, tone, text);
    }

    /// Tune to a frequency from 430 to 438 megahertz. Says whether `text` was one.
    pub fn tune(&mut self, text: &str) -> bool {
        let mhz = text.parse().ok();
        let Some(mhz) = mhz.filter(|mhz| (430.0..=438.0).contains(mhz)) else {
            return false;
        };
        self.coarse = round((mhz - 430.0) / 0.08);
        let rest = mhz - 430.0 - self.coarse * 0.08;
        self.fine = round(50.0 + rest / 0.002).clamp(0.0, 100.0);
        true
    }

    /// Carry out a typed command: a frequency, `BW` and a width in kilohertz, a mode, `LOCK` or
    /// `UNLOCK`.
    pub fn run(&mut self, command: &str) {
        let text = command.trim().to_uppercase();
        if text.is_empty() {
            return;
        }
        let digits = text.strip_prefix("BW").map(str::trim_start);
        let digits = digits.filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        let known = if let Some(width) = digits.and_then(|n| n.parse::<f64>().ok()) {
            let center = f64::midpoint(self.passband.start, self.passband.end);
            let span = round(width / (BIN_MHZ * 1000.0)).clamp(1.0, 30.0);
            let start = round(center - span / 2.0).clamp(0.0, BINS as f64 - span);
            self.passband = Interval::new(start, start + span);
            true
        } else if let Some(mode) = Mode::parse(&text) {
            self.mode = mode;
            true
        } else if text == "LOCK" || text == "UNLOCK" {
            self.lock = text == "LOCK";
            true
        } else {
            !self.lock && self.tune(&text)
        };
        self.reply = format!("{} {text}", if known { "OK" } else { "ERR" });
    }
}

/// Forget all but the newest `count`.
fn keep_last<T>(list: &mut Vec<T>, count: usize) {
    list.drain(..list.len().saturating_sub(count));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(receiver: &mut Receiver, seconds: u32) {
        for _ in 0..seconds * 15 {
            receiver.advance(1.0 / 15.0);
        }
    }

    #[test]
    fn opens_on_a_strong_signal_with_a_full_waterfall() {
        let receiver = Receiver::default();
        assert_eq!(receiver.fall.len(), FALL_ROWS);
        assert_eq!(receiver.peaks.len(), BINS);
        let reception = receiver.receive();
        assert_eq!(reception.target.as_ref().unwrap().id, "A1");
        assert_eq!((reception.rssi, reception.snr), (73.0, 59.0));
        assert!((reception.tuned - 433.92).abs() < 1e-9);
        assert_eq!(reception.drift(), 0.0);
        assert_eq!(reception.error_rate(Mode::Fm), "3E-7");
        assert_eq!(reception.error_rate(Mode::Cw), "8E-2");
        assert_eq!(receiver.bandwidth(), 200.0);
    }

    #[test]
    fn hears_less_with_less_gain() {
        let mut receiver = Receiver::default();
        let loud = receiver.receive();
        receiver.gain = 0.0;
        let quiet = receiver.receive();
        assert!(quiet.rssi < loud.rssi);
        assert!(!quiet.open);
        assert_eq!(quiet.error_rate(Mode::Fm), "0.50");
    }

    #[test]
    fn notches_the_strongest_signal_outside_the_passband() {
        let mut receiver = Receiver {
            t: 2.0,
            ..Receiver::default()
        };
        let strongest = |receiver: &Receiver| {
            let spectrum = receiver.receive().spectrum;
            spectrum[38..].iter().copied().fold(0.0, f64::max)
        };
        let before = strongest(&receiver);
        receiver.notch = true;
        assert!(strongest(&receiver) < before);
    }

    #[test]
    fn logs_bursts_and_packets_as_time_passes() {
        let mut receiver = Receiver::default();
        run(&mut receiver, 30);
        assert!(receiver.decoded > 5);
        assert!(!receiver.lane(Lane::Burst).is_empty());
        assert!(receiver.lane(Lane::Error).is_empty());
        assert!(receiver.entries.len() <= 40);
        assert_eq!(receiver.history.len(), 48);
        let ids: Vec<usize> = receiver.entries.iter().map(|entry| entry.id).collect();
        assert!(ids.windows(2).all(|pair| pair[1] == pair[0] + 1));
        receiver.mode = Mode::Cw;
        run(&mut receiver, 6);
        assert!(!receiver.lane(Lane::Error).is_empty());
    }

    #[test]
    fn holds_and_restarts_a_capture() {
        let mut receiver = Receiver::default();
        run(&mut receiver, 2);
        receiver.capture();
        assert!(!receiver.capturing);
        assert_eq!(receiver.baseline, receiver.receive().rssi);
        run(&mut receiver, 1);
        receiver.capture();
        assert!(receiver.capturing);
        assert_eq!(receiver.capture_start, receiver.t);
        assert_eq!(receiver.last_capture.len(), 1);
    }

    #[test]
    fn decodes_only_in_the_mode_of_the_target() {
        let mut receiver = Receiver::default();
        receiver.decode();
        assert_eq!(receiver.entries.last().unwrap().text, "A1 DECODED");
        receiver.mode = Mode::Cw;
        receiver.decode();
        assert_eq!(receiver.entries.last().unwrap().text, "A1 IS FM");
        assert!(receiver.tune("437.5"));
        receiver.decode();
        assert_eq!(receiver.entries.last().unwrap().text, "NO SIGNAL");
        assert_eq!(receiver.decoded, 1);
    }

    #[test]
    fn keeps_three_injected_signals_for_four_seconds() {
        let mut receiver = Receiver::default();
        for _ in 0..4 {
            receiver.inject();
        }
        let ids: Vec<_> = receiver.injected.iter().map(|e| e.id.as_ref()).collect();
        assert_eq!(ids, ["X8", "X9", "X10"]);
        run(&mut receiver, 5);
        assert!(receiver.injected.is_empty());
    }

    #[test]
    fn replays_the_end_of_a_capture() {
        let mut receiver = Receiver::default();
        run(&mut receiver, 8);
        receiver.replay();
        let last: Vec<_> = receiver.entries.iter().rev().take(5).collect();
        assert_eq!(last[0].text, "REPLAY DONE");
        assert!(last[1..].iter().all(|entry| entry.text == "REPLAY"));
    }

    #[test]
    fn understands_commands() {
        let mut receiver = Receiver::default();
        receiver.run("  ");
        assert_eq!(receiver.reply, "READY");
        receiver.run("435.05");
        assert_eq!(receiver.reply, "OK 435.05");
        assert!((receiver.receive().tuned - 435.05).abs() < 1e-9);
        receiver.run("bw 400");
        assert_eq!(receiver.passband, Interval::new(22.0, 42.0));
        receiver.run("ssb");
        assert_eq!(receiver.mode, Mode::Ssb);
        receiver.run("lock");
        assert!(receiver.lock);
        receiver.run("434");
        assert_eq!(receiver.reply, "ERR 434");
        receiver.run("unlock");
        receiver.run("BW");
        assert_eq!(receiver.reply, "ERR BW");
        receiver.run("440");
        assert_eq!(receiver.reply, "ERR 440");
    }
}
