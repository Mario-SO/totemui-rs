//! Poll the stations, run the count, and follow the flight.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window, div, px,
};
use totemui::{
    Alert, BlipKind, Button, Chart, ChartOm, ChartSeries, Clock, Dialog, DialogTone, EventLanes,
    EventLanesOm, Label, LampState, LaneEvent, LanePlayhead, LaneTrack, Live, LiveState, Log,
    LogEntry, LogLevel, MarkerShape, Meter, MeterOm, Part, Plot, Scale, Scope, ScopeBlip, ScopeOm,
    ScopeSweep, Selector, SelectorOption, StateLamp, StateLampOm, Status, Switch, TimeAxis,
    TimeAxisTicks, Tone, Treatment, Value, prelude::*,
};

use super::layout::{FRAME, GAP, WIDE, bar, panel, panels, row, screen, ticker};

const STATIONS: [&str; 5] = ["PROPULSION", "GUIDANCE", "WEATHER", "RANGE", "RECOVERY"];
const TANKS: [(&str, Tone); 2] = [("LOX", Tone::Blue), ("RP1", Tone::Pink)];
const SPEEDS: [(&str, &str); 3] = [("1", "1×"), ("4", "4×"), ("8", "8×")];

/// Where the count starts and the flight ends, in seconds from liftoff.
const OPENING: f64 = -20.0;
const ORBIT: f64 = 150.0;

/// Something the launch director says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Call {
    pub at: f64,
    pub text: &'static str,
    pub level: LogLevel,
}

const fn call(at: f64, text: &'static str, level: LogLevel) -> Call {
    Call { at, text, level }
}

const CALLS: [Call; 8] = [
    call(-15.0, "INTERNAL POWER", LogLevel::Info),
    call(-8.0, "TANKS PRESSED", LogLevel::Info),
    call(-3.0, "IGNITION", LogLevel::Warn),
    call(0.0, "LIFTOFF", LogLevel::Good),
    call(58.0, "MAX Q", LogLevel::Warn),
    call(96.0, "ENGINE CUTOFF", LogLevel::Info),
    call(100.0, "STAGE SEPARATION", LogLevel::Good),
    call(ORBIT, "ORBIT", LogLevel::Good),
];

/// The height in kilometers, `time` seconds after liftoff.
pub fn altitude(time: f64) -> f64 {
    200.0 * (time.max(0.0) / ORBIT).powf(1.7).min(1.0)
}

/// The speed in percent of the one in orbit.
pub fn speed(time: f64) -> f64 {
    100.0 * (time.max(0.0) / ORBIT).powf(1.4).min(1.0)
}

/// How much of a tank is left, in percent. The second tank drains a little faster.
pub fn propellant(time: f64, tank: usize) -> f64 {
    let burned = (time / 96.0).clamp(0.0, 1.0);
    (100.0 - burned * (92.0 + tank as f64 * 4.0)).max(4.0)
}

/// A time as in `T-00:20`.
pub fn clock_text(time: f64) -> String {
    let sign = if time < 0.0 { '-' } else { '+' };
    let whole = time.floor().abs() as u32;
    format!("T{sign}{:02}:{:02}", whole / 60, whole % 60)
}

/// The count and the flight. Replace [`Flight::advance`] with your telemetry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    /// Seconds from liftoff.
    pub time: f64,
    pub aborted: bool,
}

impl Flight {
    pub fn new() -> Self {
        Self {
            time: OPENING,
            aborted: false,
        }
    }

    /// Let time pass. Returns what happened on the way.
    pub fn advance(&mut self, seconds: f64) -> impl Iterator<Item = Call> + use<> {
        let before = self.time;
        let after = (before + seconds).min(ORBIT);
        self.time = after;
        CALLS
            .into_iter()
            .filter(move |call| call.at > before && call.at <= after)
    }

    pub fn is_flying(&self) -> bool {
        self.time >= 0.0 && !self.aborted
    }

    pub fn is_finished(&self) -> bool {
        self.time >= ORBIT
    }

    /// A curve over the whole flight, with a point every two seconds up to now.
    pub fn history(&self, at: fn(f64) -> f64) -> Vec<f64> {
        let seen = self.time.floor().max(1.0);
        (0..76)
            .map(|index| f64::from(index) * 2.0)
            .map(|time| if time <= seen { at(time) } else { f64::NAN })
            .collect()
    }
}

/// The events as marks on lanes that start with the count.
fn tracks() -> [LaneTrack; 3] {
    let track = |name: &'static str, times: &[f64], shape, tone| {
        let event = |time: &f64| LaneEvent::new(time - OPENING, shape).tone(tone);
        LaneTrack::new(name, name, times.iter().map(event))
    };
    [
        track(
            "VEH",
            &[-15.0, 0.0, 58.0],
            MarkerShape::Diamond,
            Tone::Green,
        ),
        track("ENG", &[-8.0, -3.0, 96.0], MarkerShape::Square, Tone::Pink),
        track("STG", &[100.0, ORBIT], MarkerShape::Cross, Tone::Blue),
    ]
}

pub struct Launch {
    clock: Clock,
    /// Runs the count while there is one.
    ticker: Option<Subscription>,
    running: bool,
    flight: Flight,
    rate: SharedString,
    /// Whether each of [`STATIONS`] is ready.
    go: [bool; STATIONS.len()],
    asking: bool,
    entries: Vec<LogEntry>,
}

impl Launch {
    pub fn new(clock: &Clock) -> Self {
        let mut launch = Self {
            clock: clock.clone(),
            ticker: None,
            running: false,
            flight: Flight::new(),
            rate: "4".into(),
            go: STATIONS.map(|name| name != "WEATHER"),
            asking: false,
            entries: Vec::new(),
        };
        launch.write("POLL THE STATIONS", LogLevel::Info);
        launch
    }

    fn write(&mut self, text: impl Into<SharedString>, level: LogLevel) {
        self.write_at(self.flight.time, text, level);
    }

    fn write_at(&mut self, time: f64, text: impl Into<SharedString>, level: LogLevel) {
        let entry = LogEntry::new(self.entries.len(), text)
            .time(clock_text(time))
            .source("LD")
            .level(level);
        self.entries.push(entry);
    }

    fn set_running(&mut self, running: bool, cx: &mut Context<Self>) {
        self.running = running;
        self.ticker = running
            .then(|| ticker(&self.clock, cx, Self::tick))
            .flatten();
    }

    fn tick(&mut self, seconds: f64, cx: &mut Context<Self>) {
        let rate: f64 = self.rate.parse().unwrap_or(1.0);
        for call in self.flight.advance(seconds * rate) {
            self.write_at(call.at, call.text, call.level);
        }
        if self.flight.is_finished() {
            self.set_running(false, cx);
        }
        cx.notify();
    }

    fn poll(&mut self, station: usize, go: bool, cx: &mut Context<Self>) {
        self.go[station] = go;
        let name = STATIONS[station];
        if go {
            self.write(format!("{name} GO"), LogLevel::Good);
        } else {
            self.write(format!("{name} NO GO"), LogLevel::Warn);
        }
        // A station can stop the count, but nobody can stop a rocket.
        if !go && self.flight.time < 0.0 && self.running {
            self.set_running(false, cx);
            self.write("HOLD", LogLevel::Warn);
        }
        cx.notify();
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        let running = !self.running;
        self.set_running(running, cx);
        let text = if running { "COUNT RESUMED" } else { "HOLD" };
        self.write(text, LogLevel::Info);
        cx.notify();
    }

    fn recycle(&mut self, cx: &mut Context<Self>) {
        self.set_running(false, cx);
        self.flight = Flight::new();
        self.entries.clear();
        self.write("COUNT RECYCLED", LogLevel::Info);
        cx.notify();
    }

    fn abort(&mut self, cx: &mut Context<Self>) {
        self.asking = false;
        self.set_running(false, cx);
        self.flight.aborted = true;
        self.write("ABORT", LogLevel::Error);
        cx.notify();
    }

    fn waiting(&self) -> Vec<&'static str> {
        let stations = STATIONS.into_iter().zip(self.go);
        stations
            .filter_map(|(name, go)| (!go).then_some(name))
            .collect()
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let over = self.flight.aborted || self.flight.is_finished();
        let live = if self.running {
            LiveState::Live
        } else if self.flight.aborted {
            LiveState::Offline
        } else {
            LiveState::Held
        };
        let speeds = SPEEDS.map(|(id, label)| SelectorOption::new(id, label));
        let speed = Selector::new("speed", "Speed", self.rate.clone(), speeds).on_change(
            cx.listener(|launch, rate: &SharedString, _, cx| {
                launch.rate = rate.clone();
                cx.notify();
            }),
        );
        let count = if over {
            Button::new("recycle", "RECYCLE")
                .on_click(cx.listener(|launch, _, _, cx| launch.recycle(cx)))
        } else {
            let action = if self.running { "HOLD" } else { "RESUME COUNT" };
            let locked = self.flight.is_flying() && self.running;
            Button::new("count", action)
                .disabled(self.go.contains(&false) || locked)
                .on_click(cx.listener(|launch, _, _, cx| launch.toggle(cx)))
        };
        let abort = Button::new("abort", "ABORT")
            .disabled(over)
            .on_click(cx.listener(|launch, _, _, cx| {
                launch.asking = true;
                cx.notify();
            }));
        bar()
            .mb(px(8.0))
            .child(row().child(Value::new("FLIGHT 07")).child(Live::new(live)))
            .child(row().child(speed).child(count).child(abort))
    }

    fn alert(&self, width: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let waiting = self.waiting();
        let alert = if self.flight.aborted {
            Alert::new("aborted", "ABORTED")
                .level(LogLevel::Error)
                .message("Recycle to start a new count.")
        } else if !waiting.is_empty() && self.flight.time < 0.0 {
            let all = Button::new("all", "ALL GO").on_click(cx.listener(|launch, _, _, cx| {
                launch.go = [true; STATIONS.len()];
                launch.write("ALL STATIONS GO", LogLevel::Good);
                cx.notify();
            }));
            Alert::new("waiting", format!("WAITING ON {}", waiting.join(", ")))
                .level(LogLevel::Warn)
                .message("Every station must be GO before the count can run.")
                .action(all)
        } else {
            return None;
        };
        let alert = div().mb(px(GAP)).child(alert.width(width));
        Some(alert.into_any_element())
    }

    fn stations(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let stations = STATIONS.into_iter().zip(self.go).enumerate();
        let rows = stations.map(|(index, (name, go))| {
            let switch = Switch::new(name, name, go)
                .disabled(self.flight.is_flying())
                .on_change(cx.listener(move |launch, go: &bool, _, cx| {
                    launch.poll(index, *go, cx);
                }));
            let lamp = if go { LampState::On } else { LampState::Off };
            let tone = if go { Tone::Paper } else { Tone::Pink };
            bar().child(Label::new(name).tone(tone)).child(
                row()
                    .gap_x(px(6.0))
                    .child(switch)
                    .child(StateLamp::new(lamp).om(StateLampOm::none())),
            )
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .children(rows)
    }

    fn ascent(&self, width: f32) -> gpui::Div {
        let flight = self.flight;
        let treatment = if flight.is_flying() {
            Treatment::Accent
        } else {
            Treatment::Plain
        };
        let count = Value::new(clock_text(flight.time))
            .treatment(treatment)
            .scale(3);
        let status = Status::new([
            ("ALT KM", format!("{:.1}", altitude(flight.time))),
            ("KM/S", format!("{:.2}", speed(flight.time) * 0.078)),
        ]);
        let height = |time| altitude(time) / 2.0;
        let series = [
            ChartSeries::new("alt", "ALTITUDE", flight.history(height)).tone(Tone::Green),
            ChartSeries::new("vel", "VELOCITY", flight.history(speed)).tone(Tone::Blue),
        ];
        let chart = Chart::new("ascent", "Ascent", series)
            .plot(Plot::Line)
            .width((width - 44.0).clamp(160.0, 720.0))
            .height(130.0)
            .span((0.0, ORBIT))
            .format(|value| format!("{value:.0}"))
            .om(ChartOm::new()
                .scale(Part::with(|scale: Scale| scale.ticks([0.0, 50.0, 100.0])))
                .axis(Part::with(|axis: Scale| axis.ticks([0.0, 75.0, ORBIT]))));
        div().child(bar().child(count).child(status)).child(chart)
    }

    fn downrange(&self) -> gpui::Div {
        let flight = self.flight;
        let climb = flight.time.max(0.0) / ORBIT;
        let place = (-44.0 + 88.0 * climb, -40.0 + 76.0 * climb.powf(0.6));
        let tone = if flight.aborted {
            Tone::Red
        } else {
            Tone::Green
        };
        let blips = [
            ScopeBlip::new("pad", (-44.0, -40.0), BlipKind::Cross)
                .tone(Tone::Muted)
                .tag("PAD"),
            ScopeBlip::new("veh", place, BlipKind::Diamond)
                .tone(tone)
                .tag("F07"),
        ];
        let sweep = if flight.is_flying() && !flight.is_finished() {
            ScopeSweep::Scanning
        } else {
            ScopeSweep::Still
        };
        let scope = Scope::new("downrange", blips)
            .size(160.0)
            .sweep(sweep)
            .angle((flight.time * 40.0).rem_euclid(360.0))
            .om(ScopeOm::new().tags(true));
        let tanks = TANKS.iter().enumerate().map(|(index, (name, tone))| {
            let left = Meter::new(propellant(flight.time, index))
                .length(150.0)
                .om(MeterOm::new().scale(false))
                .id(*name)
                .aria_label(*name);
            row().child(Label::new(*name).tone(*tone)).child(left)
        });
        div().child(scope).children(tanks)
    }

    fn sequence(&self, width: f32) -> gpui::Div {
        let (elapsed, span) = (self.flight.time - OPENING, ORBIT - OPENING);
        let length = (width - 60.0).max(140.0);
        div()
            .child(
                EventLanes::new(tracks(), (0.0, span))
                    .length(length)
                    .om(EventLanesOm::new().playhead(LanePlayhead::new(elapsed))),
            )
            .child(
                TimeAxis::new(elapsed, span)
                    .length(length)
                    .ticks(TimeAxisTicks::Major),
            )
    }

    fn dialog(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let message = if self.flight.is_flying() {
            "The vehicle is in the air. This ends the flight."
        } else {
            "The count will have to start again."
        };
        let carry_on =
            Button::new("continue", "CONTINUE").on_click(cx.listener(|launch, _, _, cx| {
                launch.asking = false;
                cx.notify();
            }));
        let abort = Button::new("confirm", "ABORT")
            .on_click(cx.listener(|launch, _, _, cx| launch.abort(cx)));
        Dialog::new("ask", "ABORT THE LAUNCH", self.asking)
            .tone(DialogTone::Danger)
            .message(message)
            .on_change(cx.listener(|launch, open: &bool, _, cx| {
                launch.asking = *open;
                cx.notify();
            }))
            .action(carry_on)
            .action(abort)
    }

    fn content(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let wide = width >= WIDE;
        let (left, middle, right) = if wide {
            (236.0, width - 236.0 - 220.0 - 2.0 * GAP, 220.0)
        } else {
            (width, width, width)
        };
        let callouts = Log::new("callouts", "Callouts", self.entries.clone())
            .lines(5)
            .width(width - FRAME);
        div()
            .child(self.header(cx))
            .children(self.alert(width, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(
                        panels(wide)
                            .child(panel("GO / NO GO", left, div().child(self.stations(cx))))
                            .child(panel("FLIGHT", middle, self.ascent(middle - FRAME)))
                            .child(panel("DOWNRANGE", right, self.downrange())),
                    )
                    .child(panel("SEQUENCE", width, self.sequence(width - FRAME)))
                    .child(panel("CALLOUTS", width, div().child(callouts))),
            )
            .child(self.dialog(cx))
    }
}

impl Render for Launch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        screen("Launch control", cx, |launch, width, _, cx| {
            launch.content(width, cx)
        })
    }
}
