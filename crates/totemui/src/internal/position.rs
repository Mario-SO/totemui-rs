//! Points on a plot of whole pixels.

use crate::internal::range::setting;
use crate::types::{AxisRange, Point, RangeError};

pub(crate) const PAD_RANGE: AxisRange = AxisRange::new(-64.0, 64.0);
pub(crate) const PLOT_SIZE: i32 = 128;

/// A pixel on a plot. Unlike [`Point`], positive `y` is down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Pixel {
    pub(crate) x: i32,
    pub(crate) y: i32,
}

fn fraction(value: f64, AxisRange { min, max, .. }: AxisRange) -> Result<f64, RangeError> {
    if max > min && (max - min).is_finite() && value.is_finite() {
        Ok(((value - min) / (max - min)).clamp(0.0, 1.0))
    } else {
        Err(RangeError::new(
            "Expected a finite coordinate and increasing axis bounds",
        ))
    }
}

/// Preserve the origin and clip the far edge to the last visible pixel.
pub(crate) fn project(
    point: Point,
    x: AxisRange,
    y: AxisRange,
    size: i32,
) -> Result<Pixel, RangeError> {
    let place = |fraction: f64| ((f64::from(size) * fraction).round() as i32).min(size - 1);
    Ok(Pixel {
        x: place(fraction(point.x, x)?),
        y: place(1.0 - fraction(point.y, y)?),
    })
}

/// Map a pointer position, in pixels, back into the same axes. Positive `y` is up.
pub(crate) fn unproject(
    pixel: Point,
    x: AxisRange,
    y: AxisRange,
    size: f64,
) -> Result<Point, RangeError> {
    let value = |at: f64, axis: AxisRange| {
        setting(
            axis.min + (axis.max - axis.min) * at / size,
            axis.min,
            axis.max,
            axis.step,
        )
    };
    Ok(Point {
        x: value(pixel.x, x)?,
        y: value(size - pixel.y, y)?,
    })
}

/// Visit the pixels of a path, with the number of steps taken so far.
///
/// Bresenham segments keep the one-pixel path sharp even when a trail doubles back.
pub(crate) fn trace(path: &[Pixel], mut visit: impl FnMut(Pixel, usize)) {
    let mut step = 0;
    for pair in path.windows(2) {
        let [Pixel { mut x, mut y }, next] = [pair[0], pair[1]];
        let (dx, dy) = ((next.x - x).abs(), (next.y - y).abs());
        let (sx, sy) = (
            if x < next.x { 1 } else { -1 },
            if y < next.y { 1 } else { -1 },
        );
        let mut error = dx - dy;
        loop {
            visit(Pixel { x, y }, step);
            if x == next.x && y == next.y {
                break;
            }
            step += 1;
            let twice = 2 * error;
            if twice >= -dy {
                error -= dy;
                x += sx;
            }
            if twice <= dx {
                error += dx;
                y += sy;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_the_origin_and_clips_the_edges() {
        let at = |x, y| project(Point::new(x, y), PAD_RANGE, PAD_RANGE, PLOT_SIZE).unwrap();
        assert_eq!(at(0.0, 0.0), Pixel { x: 64, y: 64 });
        assert_eq!(at(64.0, -64.0), Pixel { x: 127, y: 127 });
        assert_eq!(at(-900.0, 900.0), Pixel { x: 0, y: 0 });
        assert!(project(Point::new(f64::NAN, 0.0), PAD_RANGE, PAD_RANGE, PLOT_SIZE).is_err());
    }

    #[test]
    fn unprojects_with_y_up() {
        let point = unproject(Point::new(96.0, 32.0), PAD_RANGE, PAD_RANGE, 128.0);
        assert_eq!(point, Ok(Point::new(32.0, 32.0)));
    }

    #[test]
    fn traces_connected_pixels() {
        let mut seen = Vec::new();
        trace(
            &[Pixel { x: 0, y: 0 }, Pixel { x: 3, y: 1 }],
            |pixel, step| {
                seen.push((pixel.x, pixel.y, step));
            },
        );
        assert_eq!(seen, [(0, 0, 0), (1, 0, 1), (2, 1, 2), (3, 1, 3)]);
    }
}
