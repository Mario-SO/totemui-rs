//! The vocabulary every component shares.

use std::error::Error;
use std::fmt;

/// The four signal colors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Face {
    /// The default accent.
    #[default]
    Blue,
    /// Go, on, confirmed.
    Green,
    /// Stop, live, alarm.
    Red,
    /// Pending or secondary.
    Pink,
}

/// The color of a piece of text or a mark: a [`Face`], or one of the two neutrals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Primary text.
    #[default]
    Paper,
    /// Secondary text.
    Muted,
    /// See [`Face::Blue`].
    Blue,
    /// See [`Face::Green`].
    Green,
    /// See [`Face::Red`].
    Red,
    /// See [`Face::Pink`].
    Pink,
}

impl From<Face> for Tone {
    fn from(face: Face) -> Self {
        match face {
            Face::Blue => Self::Blue,
            Face::Green => Self::Green,
            Face::Red => Self::Red,
            Face::Pink => Self::Pink,
        }
    }
}

/// The direction of a control's or a scale's travel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Orientation {
    /// Left to right.
    #[default]
    Horizontal,
    /// Bottom to top.
    Vertical,
}

impl Orientation {
    /// Whether the travel runs from bottom to top.
    pub fn is_vertical(self) -> bool {
        self == Self::Vertical
    }
}

impl From<Orientation> for gpui::Orientation {
    fn from(orientation: Orientation) -> Self {
        match orientation {
            Orientation::Horizontal => Self::Horizontal,
            Orientation::Vertical => Self::Vertical,
        }
    }
}

/// How a value spreads along its travel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Curve {
    /// Equal steps cover equal distances.
    #[default]
    Linear,
    /// Each octave gets equal room. Needs a minimum above zero.
    Log,
}

/// A span of time or of values, from `start` to `end`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Interval {
    /// The low end.
    pub start: f64,
    /// The high end.
    pub end: f64,
}

impl Interval {
    /// The span from `start` to `end`.
    pub const fn new(start: f64, end: f64) -> Self {
        Self { start, end }
    }
}

impl From<(f64, f64)> for Interval {
    fn from((start, end): (f64, f64)) -> Self {
        Self { start, end }
    }
}

/// A position in a plane. Positive `y` is up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Across.
    pub x: f64,
    /// Up.
    pub y: f64,
}

impl Point {
    /// The position at `x`, `y`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

impl From<(f64, f64)> for Point {
    fn from((x, y): (f64, f64)) -> Self {
        Self { x, y }
    }
}

/// A place on Earth, in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LatLon {
    /// North of the equator.
    pub lat: f64,
    /// East of Greenwich.
    pub lon: f64,
}

impl LatLon {
    /// The place at `lat`, `lon`.
    pub const fn new(lat: f64, lon: f64) -> Self {
        Self { lat, lon }
    }
}

impl From<(f64, f64)> for LatLon {
    fn from((lat, lon): (f64, f64)) -> Self {
        Self { lat, lon }
    }
}

/// The bounds of one axis, and the step its values land on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisRange {
    /// The low end.
    pub min: f64,
    /// The high end.
    pub max: f64,
    /// The spacing of values. It has to divide the range.
    pub step: f64,
}

impl AxisRange {
    /// The range from `min` to `max` in steps of one.
    pub const fn new(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            step: 1.0,
        }
    }

    /// The same range with another step.
    pub const fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }
}

/// What produced an edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditSource {
    /// A key, or an assistive technology acting for one.
    Keyboard,
    /// A mouse, pen or finger.
    Pointer,
    /// Typing into a field.
    Text,
    /// The scroll wheel.
    Wheel,
}

/// A settled edit, as `on_commit` handlers receive it.
///
/// `on_change` runs for every value on the way; a commit runs once, when the gesture ends
/// somewhere other than where it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edit<T> {
    /// The value the gesture settled on.
    pub value: T,
    /// What produced it.
    pub source: EditSource,
}

/// An argument outside the range an operation accepts.
///
/// Components panic with this message, because a control with impossible bounds is a mistake in
/// the program and not a state to recover from. Each one lists its conditions under "Panics".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeError(&'static str);

impl RangeError {
    pub(crate) const fn new(message: &'static str) -> Self {
        Self(message)
    }
}

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Error for RangeError {}
