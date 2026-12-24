//! One shared timer for everything on an instrument that moves.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{App, AppContext, Entity, Subscription, Task, Window};

use crate::types::RangeError;

/// The motion rates a [`Clock`] runs at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fps {
    /// 8 frames a second.
    Fps8,
    /// 12 frames a second.
    Fps12,
    /// 15 frames a second.
    #[default]
    Fps15,
    /// 24 frames a second.
    Fps24,
    /// 30 frames a second.
    Fps30,
    /// 60 frames a second.
    Fps60,
}

impl Fps {
    /// Every rate, slowest first.
    pub const CHOICES: [Self; 6] = [
        Self::Fps8,
        Self::Fps12,
        Self::Fps15,
        Self::Fps24,
        Self::Fps30,
        Self::Fps60,
    ];

    /// Frames a second.
    pub const fn hz(self) -> u32 {
        match self {
            Self::Fps8 => 8,
            Self::Fps12 => 12,
            Self::Fps15 => 15,
            Self::Fps24 => 24,
            Self::Fps30 => 30,
            Self::Fps60 => 60,
        }
    }
}

impl TryFrom<u32> for Fps {
    type Error = RangeError;

    fn try_from(hz: u32) -> Result<Self, RangeError> {
        Self::CHOICES
            .into_iter()
            .find(|fps| fps.hz() == hz)
            .ok_or(RangeError::new("Unsupported motion FPS"))
    }
}

/// Which of a clock's two rates a listener follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channel {
    /// Sweeps, needles and parallax, at the clock's [`Fps`].
    Motion,
    /// Numbers someone has to read, four times a second.
    Readout,
}

const READOUT_HZ: u32 = 4;

/// How often a sleeping clock looks for a window that opened. GPUI tells when a window it knows
/// shows, but not when there is a new one.
const LOOK: Duration = Duration::from_secs(1);

/// The shortest wait between two looks at the time. It keeps rounding from spinning the loop.
const LEAST_WAIT: Duration = Duration::from_millis(1);

type Tick = Rc<dyn Fn(f64, &mut App)>;

struct Listener {
    tick: Tick,
    /// Cleared when the subscription drops, so that a listener removed mid-tick stays silent.
    live: Rc<Cell<bool>>,
}

struct Rate {
    hz: u32,
    elapsed: f64,
    listeners: Vec<Listener>,
}

impl Rate {
    fn new(hz: u32) -> Self {
        Self {
            hz,
            elapsed: 0.0,
            listeners: Vec::new(),
        }
    }

    /// Drop listeners whose subscriptions are gone. An idle channel forgets its fraction of a step.
    fn sweep(&mut self) -> bool {
        self.listeners.retain(|listener| listener.live.get());
        if self.listeners.is_empty() {
            self.elapsed = 0.0;
        }
        !self.listeners.is_empty()
    }

    /// The milliseconds to report, once at least one step has passed. Missed frames coalesce
    /// into one update without slowing the animation.
    fn advance(&mut self, ms: f64) -> Option<f64> {
        if self.listeners.is_empty() {
            return None;
        }
        self.elapsed += ms;
        let steps = (self.elapsed * f64::from(self.hz) / 1000.0 + 1e-9).floor();
        if steps < 1.0 {
            return None;
        }
        let delta = steps * 1000.0 / f64::from(self.hz);
        self.elapsed -= delta;
        Some(delta)
    }

    fn until_next_step(&self) -> Option<Duration> {
        (!self.listeners.is_empty()).then(|| {
            let ms = 1000.0 / f64::from(self.hz) - self.elapsed;
            Duration::from_secs_f64(ms.max(0.0) / 1000.0).max(LEAST_WAIT)
        })
    }
}

/// The state behind a [`Clock`]. It notifies its observers when the rate changes.
pub struct ClockState {
    fps: Fps,
    motion: Rate,
    readout: Rate,
    last: Instant,
    runner: Option<Task<()>>,
    /// Waits for a hidden window to show. Empty while the clock is awake.
    asleep: Vec<Subscription>,
}

/// A timer to share between everything that moves on one instrument.
///
/// It only runs while something is subscribed, and sleeps while every window is hidden. The time
/// asleep does not count, and an app without windows counts as visible. Subscribe while a display
/// is active, and drop the subscription when it is not.
///
/// ```no_run
/// # use gpui::Context;
/// # use totemui::{Channel, Clock, Fps};
/// # struct Radar { angle: f64, _sweep: gpui::Subscription }
/// impl Radar {
///     fn new(clock: &Clock, cx: &mut Context<Self>) -> Self {
///         let radar = cx.weak_entity();
///         let sweep = clock.subscribe(Channel::Motion, cx, move |ms, cx| {
///             radar
///                 .update(cx, |radar, cx| {
///                     radar.angle = (radar.angle + ms * 0.06) % 360.0;
///                     cx.notify();
///                 })
///                 .ok();
///         });
///         Self { angle: 0.0, _sweep: sweep }
///     }
/// }
/// ```
#[derive(Clone)]
pub struct Clock(Entity<ClockState>);

impl Clock {
    /// A clock whose motion channel runs at `fps`.
    pub fn new(fps: Fps, cx: &mut App) -> Self {
        let last = cx.background_executor().now();
        Self(cx.new(|_| ClockState {
            fps,
            motion: Rate::new(fps.hz()),
            readout: Rate::new(READOUT_HZ),
            last,
            runner: None,
            asleep: Vec::new(),
        }))
    }

    /// The rate of the motion channel. Observe [`Clock::entity`] to hear about changes.
    pub fn fps(&self, cx: &App) -> Fps {
        self.0.read(cx).fps
    }

    /// Change the rate of the motion channel, keeping the fraction of a frame already elapsed.
    pub fn set_fps(&self, fps: Fps, cx: &mut App) {
        self.0.update(cx, |state, cx| {
            if state.fps != fps {
                state.fps = fps;
                state.motion.hz = fps.hz();
                cx.notify();
            }
        });
    }

    /// The clock's state, for `cx.observe`.
    pub fn entity(&self) -> &Entity<ClockState> {
        &self.0
    }

    /// Call `tick` with the milliseconds since its last call, until the subscription drops.
    pub fn subscribe(
        &self,
        channel: Channel,
        cx: &mut App,
        tick: impl Fn(f64, &mut App) + 'static,
    ) -> Subscription {
        let live = Rc::new(Cell::new(true));
        let listener = Listener {
            tick: Rc::new(tick),
            live: live.clone(),
        };
        let now = cx.background_executor().now();
        self.0.update(cx, |state, _| {
            let running = state.motion.sweep() | state.readout.sweep();
            match channel {
                Channel::Motion => state.motion.listeners.push(listener),
                Channel::Readout => state.readout.listeners.push(listener),
            }
            if !running {
                state.last = now;
            }
        });
        // A new listener can be due before the current wait ends, so start a fresh one.
        run(&self.0, cx);
        Subscription::new(move || live.set(false))
    }
}

impl ClockState {
    fn next_wait(&mut self) -> Option<Duration> {
        self.motion.sweep();
        self.readout.sweep();
        let least = self
            .motion
            .until_next_step()
            .into_iter()
            .chain(self.readout.until_next_step())
            .min();
        least.map(|wait| if self.asleep.is_empty() { wait } else { LOOK })
    }
}

/// Start the clock's loop, in place of the one it has. It ends when nothing listens.
fn run(clock: &Entity<ClockState>, cx: &mut App) {
    let weak = clock.downgrade();
    let runner = cx.spawn(async move |cx| {
        while let Some(wait) = cx.update(|cx| {
            let clock = weak.upgrade()?;
            let asleep = watch(&clock, cx);
            let now = cx.background_executor().now();
            clock.update(cx, |state, _| {
                // The time asleep does not count, whatever woke the clock.
                if asleep.is_empty() && !state.asleep.is_empty() {
                    state.last = now;
                }
                state.asleep = asleep;
                state.next_wait()
            })
        }) {
            cx.background_executor().timer(wait).await;
            cx.update(|cx| {
                if let Some(clock) = weak.upgrade() {
                    advance(&clock, cx);
                }
            });
        }
    });
    clock.update(cx, |state, _| state.runner = Some(runner));
}

/// While every window is hidden, wake `clock` as soon as one shows. Otherwise there is nothing to
/// wait for.
fn watch(clock: &Entity<ClockState>, cx: &mut App) -> Vec<Subscription> {
    if visible(cx) {
        return Vec::new();
    }
    let mut watches = Vec::new();
    for window in cx.windows() {
        let weak = clock.downgrade();
        let wake = move |_, _: &mut Window, cx: &mut App| {
            if let Some(clock) = weak.upgrade() {
                run(&clock, cx);
            }
        };
        let watch = window.update(cx, |_, window, _| window.observe_window_visibility(wake));
        watches.extend(watch.ok());
    }
    watches
}

/// Whether at least one window can show a frame. An app without windows counts as visible.
fn visible(cx: &mut App) -> bool {
    let windows = cx.windows();
    windows.is_empty()
        || windows.into_iter().any(|window| {
            window
                .update(cx, |_, window, _| window.is_visible())
                .unwrap_or(false)
        })
}

fn advance(state: &Entity<ClockState>, cx: &mut App) {
    let hidden = !visible(cx);
    let now = cx.background_executor().now();
    let due = state.update(cx, |state, _| {
        let ms = now.duration_since(state.last).as_secs_f64() * 1000.0;
        state.last = now;
        // A window may have opened since the last look, but the wait before it was asleep.
        if hidden || !state.asleep.is_empty() {
            return Vec::new();
        }
        let mut due = Vec::new();
        for rate in [&mut state.motion, &mut state.readout] {
            if let Some(delta) = rate.advance(ms) {
                due.extend(
                    rate.listeners
                        .iter()
                        .map(|listener| (listener.tick.clone(), listener.live.clone(), delta)),
                );
            }
        }
        due
    });
    for (tick, live, delta) in due {
        if live.get() {
            tick(delta, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{AnyWindowHandle, EmptyView, TestAppContext, WindowVisibility};

    use super::*;

    fn record(
        clock: &Clock,
        channel: Channel,
        cx: &mut TestAppContext,
    ) -> (Rc<RefCell<Vec<f64>>>, Subscription) {
        let ticks = Rc::new(RefCell::new(Vec::new()));
        let subscription = cx.update(|cx| {
            let ticks = ticks.clone();
            clock.subscribe(channel, cx, move |ms, _| ticks.borrow_mut().push(ms))
        });
        (ticks, subscription)
    }

    fn run(ms: u64, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    }

    #[test]
    fn parses_supported_rates_only() {
        assert_eq!(Fps::try_from(24), Ok(Fps::Fps24));
        assert!(Fps::try_from(25).is_err());
    }

    #[test]
    fn coalesces_missed_frames_and_keeps_the_remainder() {
        let mut rate = Rate::new(10);
        rate.listeners.push(Listener {
            tick: Rc::new(|_, _| {}),
            live: Rc::new(Cell::new(true)),
        });
        assert_eq!(rate.advance(99.0), None);
        assert_eq!(rate.advance(251.0), Some(300.0));
        assert_eq!(rate.elapsed, 50.0);
        assert_eq!(rate.advance(50.0), Some(100.0));
    }

    #[gpui::test]
    fn runs_both_channels_at_their_own_rate(cx: &mut TestAppContext) {
        let clock = cx.update(|cx| Clock::new(Fps::Fps8, cx));
        let (motion, _motion) = record(&clock, Channel::Motion, cx);
        let (readout, _readout) = record(&clock, Channel::Readout, cx);
        for _ in 0..100 {
            run(10, cx);
        }
        assert_eq!(motion.borrow().iter().sum::<f64>(), 1000.0);
        assert_eq!(readout.borrow().iter().sum::<f64>(), 1000.0);
        assert_eq!(readout.borrow().len(), 4);
    }

    #[gpui::test]
    fn stops_when_nothing_listens(cx: &mut TestAppContext) {
        let clock = cx.update(|cx| Clock::new(Fps::Fps8, cx));
        let (ticks, subscription) = record(&clock, Channel::Motion, cx);
        run(125, cx);
        assert_eq!(ticks.borrow().len(), 1);
        drop(subscription);
        run(1000, cx);
        assert_eq!(ticks.borrow().len(), 1);
        // The idle second does not count towards the next subscription.
        let (ticks, _subscription) = record(&clock, Channel::Motion, cx);
        run(100, cx);
        assert!(ticks.borrow().is_empty());
    }

    #[gpui::test]
    fn changes_rate_and_tells_observers(cx: &mut TestAppContext) {
        let clock = cx.update(|cx| Clock::new(Fps::default(), cx));
        let changes = Rc::new(Cell::new(0));
        let _observer = cx.update(|cx| {
            let changes = changes.clone();
            cx.observe(clock.entity(), move |_, _| changes.set(changes.get() + 1))
        });
        cx.update(|cx| clock.set_fps(Fps::Fps60, cx));
        cx.update(|cx| clock.set_fps(Fps::Fps60, cx));
        assert_eq!(changes.get(), 1);
        assert_eq!(cx.update(|cx| clock.fps(cx)), Fps::Fps60);
    }

    fn window(cx: &mut TestAppContext) -> AnyWindowHandle {
        cx.add_window(|_, _| EmptyView).into()
    }

    /// When the clock last looked at the time.
    fn last_look(clock: &Clock, cx: &mut TestAppContext) -> Instant {
        cx.update(|cx| clock.0.read(cx).last)
    }

    #[gpui::test]
    fn sleeps_while_every_window_is_hidden(cx: &mut TestAppContext) {
        let (first, second) = (window(cx), window(cx));
        let clock = cx.update(|cx| Clock::new(Fps::Fps8, cx));
        let (ticks, _subscription) = record(&clock, Channel::Motion, cx);
        // One window that shows is enough.
        cx.simulate_window_visibility_change(first, WindowVisibility::Hidden);
        run(125, cx);
        assert_eq!(ticks.take(), [125.0]);

        cx.simulate_window_visibility_change(second, WindowVisibility::Hidden);
        run(125, cx);
        let asleep = last_look(&clock, cx);
        for _ in 0..7 {
            run(125, cx);
        }
        assert_eq!(last_look(&clock, cx), asleep);
        for _ in 0..80 {
            run(125, cx);
        }
        assert!(ticks.borrow().is_empty());

        // It wakes with the window, and the time asleep does not count.
        run(60, cx);
        cx.simulate_window_visibility_change(first, WindowVisibility::Visible);
        run(124, cx);
        assert!(ticks.borrow().is_empty());
        run(1, cx);
        assert_eq!(ticks.take(), [125.0]);
        run(125, cx);
        assert_eq!(ticks.take(), [125.0]);
    }

    #[gpui::test]
    fn finds_a_window_that_opens_while_the_others_are_hidden(cx: &mut TestAppContext) {
        let first = window(cx);
        let clock = cx.update(|cx| Clock::new(Fps::Fps8, cx));
        let (ticks, _subscription) = record(&clock, Channel::Motion, cx);
        cx.simulate_window_visibility_change(first, WindowVisibility::Hidden);
        run(1000, cx);
        assert!(ticks.borrow().is_empty());
        window(cx);
        run(1000, cx);
        run(125, cx);
        assert_eq!(ticks.borrow().last(), Some(&125.0));
    }

    #[gpui::test]
    fn a_new_window_that_listens_at_once_does_not_jump(cx: &mut TestAppContext) {
        let first = window(cx);
        let clock = cx.update(|cx| Clock::new(Fps::Fps8, cx));
        let (ticks, _subscription) = record(&clock, Channel::Motion, cx);
        cx.simulate_window_visibility_change(first, WindowVisibility::Hidden);
        run(1000, cx);
        run(500, cx);
        window(cx);
        let (_, _another) = record(&clock, Channel::Motion, cx);
        run(125, cx);
        assert_eq!(ticks.take(), [125.0]);
    }

    #[gpui::test]
    fn runs_again_once_the_hidden_windows_close(cx: &mut TestAppContext) {
        let only = window(cx);
        let clock = cx.update(|cx| Clock::new(Fps::Fps8, cx));
        let (ticks, _subscription) = record(&clock, Channel::Motion, cx);
        cx.simulate_window_visibility_change(only, WindowVisibility::Hidden);
        run(1000, cx);
        only.update(cx, |_, window, _| window.remove_window())
            .unwrap();
        run(1000, cx);
        run(125, cx);
        assert_eq!(ticks.borrow().last(), Some(&125.0));
    }
}
