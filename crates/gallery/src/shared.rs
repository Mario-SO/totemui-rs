//! Values that several specimens show at once: move the fader, and the meter follows.

use gpui::{App, Context, SharedString};
use totemui::{BlipKind, Clock, Fps, Interval, LiveState, Point, ScopeBlip, WheelItem};

const SAMPLES: [f64; 28] = [
    38.0, 42.0, 32.0, 35.0, 48.0, 52.0, 45.0, 45.0, 60.0, 80.0, 68.0, 35.0, 18.0, 25.0, 40.0, 45.0,
    35.0, 50.0, 60.0, 52.0, 65.0, 90.0, 78.0, 62.0, 65.0, 55.0, 60.0, 70.0,
];

const MOVEMENT: [(f64, f64); 18] = [
    (-46.0, -26.0),
    (-39.0, -13.0),
    (-30.0, -5.0),
    (-14.0, -1.0),
    (3.0, -5.0),
    (13.0, -20.0),
    (6.0, -35.0),
    (-11.0, -36.0),
    (-24.0, -20.0),
    (-20.0, 1.0),
    (-2.0, 19.0),
    (22.0, 18.0),
    (39.0, 5.0),
    (35.0, -11.0),
    (25.0, -8.0),
    (17.0, 12.0),
    (25.0, 32.0),
    (39.0, 41.0),
];

/// The choices on every wheel, clockwise from the top.
pub fn directions() -> [WheelItem; 8] {
    [
        "fork", "hold", "expand", "cut", "reframe", "cite", "branch", "synth",
    ]
    .map(|id| WheelItem::new(id, id.to_uppercase()).pinned(id == "synth"))
}

/// The contacts on every scope.
pub fn targets() -> [ScopeBlip; 5] {
    [
        ScopeBlip::new("01", (-30.0, 28.0), BlipKind::Plus),
        ScopeBlip::new("02", (19.0, 15.0), BlipKind::Tick),
        ScopeBlip::new("03", (-24.0, -7.0), BlipKind::Diamond),
        ScopeBlip::new("04", (37.0, -25.0), BlipKind::Cross),
        ScopeBlip::new("05", (0.0, -42.0), BlipKind::Dot),
    ]
}

// The Transport specimen, still to be ported, is what starts and stops playback.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Paused,
    Playing,
    Stopped,
}

// Some of these wait for their components to be ported.
#[allow(dead_code)]
pub struct Shared {
    pub clock: Clock,
    pub gain: f64,
    /// Where the gain has been, oldest first.
    pub samples: Vec<f64>,
    pub output: f64,
    pub baseline: f64,
    pub active: bool,
    pub points: Vec<Point>,
    pub playhead: f64,
    pub range: Interval,
    pub playback: Playback,
    pub step: f64,
    pub hits: u32,
    pub used: u32,
    pub direction: SharedString,
    pub instruction: SharedString,
    /// Whether specimens open with every optional part on.
    pub maximal: bool,
}

impl Shared {
    pub fn new(cx: &mut App) -> Self {
        Self {
            clock: Clock::new(Fps::default(), cx),
            gain: 70.0,
            samples: SAMPLES.into(),
            output: 50.0,
            baseline: 50.0,
            active: true,
            points: MOVEMENT.map(Point::from).into(),
            playhead: 24.0,
            range: Interval::new(12.0, 36.0),
            playback: Playback::Paused,
            step: 8.0,
            hits: 0,
            used: 700,
            direction: "expand".into(),
            instruction: "Use shorter steps.".into(),
            maximal: false,
        }
    }

    pub fn set_gain(&mut self, gain: f64, cx: &mut Context<Self>) {
        self.gain = gain;
        if self.samples.last() != Some(&gain) {
            self.samples.remove(0);
            self.samples.push(gain);
        }
        cx.notify();
    }

    /// The latest position, and the one before it.
    pub fn position(&self) -> (Point, Point) {
        match *self.points {
            [.., previous, point] => (point, previous),
            [point] => (point, point),
            [] => Default::default(),
        }
    }

    pub fn move_to(&mut self, point: Point, cx: &mut Context<Self>) {
        if self.points.last() != Some(&point) {
            self.points.remove(0);
            self.points.push(point);
        }
        cx.notify();
    }

    pub fn point_at(&mut self, direction: SharedString, cx: &mut Context<Self>) {
        self.direction = direction;
        cx.notify();
    }

    pub fn live(&self) -> LiveState {
        match self.playback {
            Playback::Playing => LiveState::Live,
            Playback::Paused => LiveState::Held,
            Playback::Stopped => LiveState::Offline,
        }
    }

    /// Put back the values that the specimen `id` shows, or all of them.
    pub fn reset(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        let seed = Self {
            clock: self.clock.clone(),
            maximal: self.maximal,
            ..Self::new(cx)
        };
        match id {
            None => *self = seed,
            Some("fader" | "value" | "meter" | "spark" | "delta") => {
                self.gain = seed.gain;
                self.samples = seed.samples;
                self.output = seed.output;
                self.baseline = seed.baseline;
            }
            Some("switch" | "lamp") => self.active = seed.active,
            Some("pad" | "grid" | "trail") => self.points = seed.points,
            Some("scrub" | "range" | "trans" | "play" | "time" | "axis" | "lane" | "live") => {
                self.playhead = seed.playhead;
                self.range = seed.range;
                self.playback = seed.playback;
            }
            Some("trig" | "step" | "count") => {
                self.step = seed.step;
                self.hits = seed.hits;
                self.used = seed.used;
            }
            Some("wheel" | "wslot" | "wsel") => self.direction = seed.direction,
            Some("input") => self.instruction = seed.instruction,
            Some(_) => {}
        }
        cx.notify();
    }
}
