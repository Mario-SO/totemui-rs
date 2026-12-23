//! Layers that shift by whole pixels as the pointer moves.

mod context;
mod layer;

use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, ParentElement, RenderOnce, Window, div};

use crate::internal::position::PAD_RANGE;
use crate::internal::scope::{Scope, Scoped};
use crate::types::{AxisRange, Point};

pub use context::ParallaxContext;
pub use layer::Layer;

/// What moves the layers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ParallaxInput {
    /// The pointer, measured across the context.
    #[default]
    Pointer,
    /// The angle of the device in degrees, from a sensor the app reads. 45° is a full shift.
    Tilt {
        /// Left to right.
        gamma: f64,
        /// Front to back.
        beta: f64,
    },
    /// A position from -1 to 1 on each axis. Positive `y` is down.
    Manual(Point),
    /// A value on a pad's axes. Positive `y` is up.
    Pad {
        /// The value.
        value: Point,
        /// The pad's horizontal axis.
        x: AxisRange,
        /// The pad's vertical axis.
        y: AxisRange,
    },
}

impl ParallaxInput {
    /// A value on an `XYPad` with its default axes, -64 to 64.
    pub fn pad(value: impl Into<Point>) -> Self {
        Self::Pad {
            value: value.into(),
            x: PAD_RANGE,
            y: PAD_RANGE,
        }
    }
}

/// Decides how far each layer shifts. [`ParallaxContext`] supplies one, and
/// [`ParallaxProvider`] accepts your own.
pub trait ParallaxSource {
    /// The shift of a layer at `depth`, in whole pixels. Every layer asks while it is drawn.
    fn offset(&self, depth: f64, cx: &mut App) -> (i32, i32);
}

/// A shared [`ParallaxSource`].
pub type ParallaxHandle = Rc<dyn ParallaxSource>;

/// The source in force for the element being rendered.
pub fn parallax(cx: &App) -> Option<ParallaxHandle> {
    Scope::current(cx)
}

/// Supplies a custom source to the layers inside it.
#[derive(IntoElement)]
pub struct ParallaxProvider {
    handle: ParallaxHandle,
    children: Vec<AnyElement>,
}

impl ParallaxProvider {
    /// Move the layers inside with `handle`.
    pub fn new(handle: ParallaxHandle) -> Self {
        Self {
            handle,
            children: Vec::new(),
        }
    }
}

impl ParentElement for ParallaxProvider {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ParallaxProvider {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        Scoped::new(self.handle, div().children(self.children))
    }
}

fn clamp_unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn pointer_unit(at: f64, start: f64, length: f64) -> f64 {
    if length > 0.0 {
        clamp_unit(2.0 * (at - start) / length - 1.0)
    } else {
        0.0
    }
}

fn pad_unit(value: f64, range: AxisRange) -> f64 {
    pointer_unit(value, range.min, range.max - range.min)
}

fn tilt_unit(degrees: f64) -> f64 {
    clamp_unit(degrees / 45.0)
}

/// Halves round towards the right and down, whichever side of the center they are on.
fn layer_offset(unit: f64, travel: f64, depth: f64) -> i32 {
    (unit * travel * clamp_unit(depth) + 0.5).floor() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_the_pointer_from_the_center() {
        assert_eq!(pointer_unit(50.0, 0.0, 100.0), 0.0);
        assert_eq!(pointer_unit(100.0, 0.0, 100.0), 1.0);
        assert_eq!(pointer_unit(-900.0, 0.0, 100.0), -1.0);
        assert_eq!(pointer_unit(50.0, 0.0, 0.0), 0.0);
        assert_eq!(pointer_unit(f64::NAN, 0.0, 100.0), 0.0);
    }

    #[test]
    fn shifts_by_whole_pixels_in_proportion_to_depth() {
        assert_eq!(layer_offset(1.0, 4.0, 1.0), 4);
        assert_eq!(layer_offset(1.0, 4.0, -9.0), -4);
        assert_eq!(layer_offset(0.6, 4.0, 1.0), 2);
        assert_eq!(layer_offset(1.0, 4.0, f64::NAN), 0);
        assert_eq!(tilt_unit(90.0), 1.0);
        assert_eq!(pad_unit(32.0, PAD_RANGE), 0.5);
    }
}
