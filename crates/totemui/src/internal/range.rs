//! The arithmetic of a value on a travel.

use crate::internal::number::tidy;
use crate::types::{Curve, RangeError};

/// Fine adjustment: the pointer moves a control at a tenth of its usual rate while Shift is held.
pub(crate) const FINE: f64 = 0.1;

/// Unwrap a value the caller of a component got wrong. See [`RangeError`] for the policy.
#[track_caller]
pub(crate) fn expect<T>(component: &str, result: Result<T, RangeError>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{component}: {error}"),
    }
}

/// Clamp a value to a range and round it to the nearest step.
pub(crate) fn setting(value: f64, min: f64, max: f64, step: f64) -> Result<f64, RangeError> {
    let count = (max - min) / step;
    let steps = count.round();
    let tolerance = (8.0 * f64::EPSILON * count).min(1e-7);
    let divides = min < max && step > 0.0 && count.is_finite() && steps >= 1.0;
    if !divides || (count - steps).abs() > tolerance {
        return Err(RangeError::new(
            "Expected finite min < max and a positive step that divides the range",
        ));
    }
    if !value.is_finite() {
        return Err(RangeError::new("Expected a finite value"));
    }
    let index = ((value - min) / step + tolerance + 0.5).floor();
    Ok(if index <= 0.0 {
        min
    } else if index >= steps {
        max
    } else {
        tidy(min + step * index)
    })
}

/// Where a value sits along its travel, from 0 to 1.
pub(crate) fn to_fraction(value: f64, min: f64, max: f64, curve: Curve) -> Result<f64, RangeError> {
    match curve {
        Curve::Linear => Ok((value - min) / (max - min)),
        Curve::Log if min > 0.0 => Ok((value / min).ln() / (max / min).ln()),
        Curve::Log => Err(LOG_MIN),
    }
}

/// The unrounded value at a point along the travel.
pub(crate) fn from_fraction(
    fraction: f64,
    min: f64,
    max: f64,
    curve: Curve,
) -> Result<f64, RangeError> {
    match curve {
        Curve::Linear => Ok(min + (max - min) * fraction),
        Curve::Log if min > 0.0 => Ok(min * (max / min).powf(fraction)),
        Curve::Log => Err(LOG_MIN),
    }
}

const LOG_MIN: RangeError = RangeError::new("A log curve requires min > 0");

/// Move by whole steps. On a log curve a step is a hundredth of the travel, so each one is the
/// same distance on screen, but never less than `step`.
pub(crate) fn nudge(
    value: f64,
    count: f64,
    min: f64,
    max: f64,
    step: f64,
    curve: Curve,
) -> Result<f64, RangeError> {
    if curve == Curve::Linear || count == 0.0 {
        return setting(value + count * step, min, max, step);
    }
    let travel = (to_fraction(value, min, max, curve)? + count / 100.0).clamp(0.0, 1.0);
    let next = setting(from_fraction(travel, min, max, curve)?, min, max, step)?;
    if next == value {
        setting(value + count.signum() * step, min, max, step)
    } else {
        Ok(next)
    }
}

/// Where a key takes a value, if it is one that moves along a travel.
pub(crate) fn press(
    key: &str,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    curve: Curve,
) -> Option<Result<f64, RangeError>> {
    // A tenth of the travel, but at least one step.
    let page = match curve {
        Curve::Linear => ((max - min) / step / 10.0).max(1.0),
        Curve::Log => 10.0,
    };
    let count = match key {
        "left" | "down" => -1.0,
        "right" | "up" => 1.0,
        "pagedown" => -page,
        "pageup" => page,
        "home" => return Some(Ok(min)),
        "end" => return Some(Ok(max)),
        _ => return None,
    };
    Some(nudge(value, count, min, max, step, curve))
}

/// Where a key takes a slider with equal steps, if it is one that moves it. A page is a tenth of
/// the range, but at least one step.
pub(crate) fn slide(
    key: &str,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
) -> Option<Result<f64, RangeError>> {
    let page = ((max - min) / 10.0).max(step);
    let next = match key {
        "left" | "down" => value - step,
        "right" | "up" => value + step,
        "pagedown" => value - page,
        "pageup" => value + page,
        "home" => min,
        "end" => max,
        _ => return None,
    };
    // Its partner may leave one thumb of a pair no room at all.
    Some(if min == max {
        Ok(min)
    } else {
        setting(next, min, max, step)
    })
}

/// Lengths land on whole pixels so that ticks and dithers stay sharp.
pub(crate) fn pixels(length: f32, least: f32) -> Result<f32, RangeError> {
    if length.is_finite() {
        Ok(length.round().max(least))
    } else {
        Err(RangeError::new("Expected a finite length in pixels"))
    }
}

/// Where a value sits in a range, held inside it. An empty range counts as its start.
pub(crate) fn clamped_fraction(value: f64, min: f64, max: f64) -> f64 {
    let fraction = (value - min) / (max - min);
    if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settles_on_the_nearest_step() {
        assert_eq!(setting(0.123, 0.0, 1.0, 0.01), Ok(0.12));
        assert_eq!(setting(0.07, 0.0, 1.0, 0.01), Ok(0.07));
        assert_eq!(setting(2.5, 0.0, 10.0, 1.0), Ok(3.0));
        assert_eq!(setting(-4.0, 0.0, 10.0, 1.0), Ok(0.0));
        assert_eq!(setting(44.0, 0.0, 10.0, 1.0), Ok(10.0));
        assert_eq!(setting(-2.5, -5.0, 5.0, 1.0), Ok(-2.0));
    }

    #[test]
    fn rejects_impossible_ranges() {
        assert!(setting(0.0, 1.0, 1.0, 1.0).is_err());
        assert!(setting(0.0, 0.0, 1.0, 0.3).is_err());
        assert!(setting(0.0, 0.0, 1.0, -1.0).is_err());
        assert!(setting(f64::NAN, 0.0, 1.0, 1.0).is_err());
        assert!(to_fraction(1.0, 0.0, 10.0, Curve::Log).is_err());
        assert!(pixels(f32::INFINITY, 1.0).is_err());
    }

    #[test]
    fn log_travel_round_trips() {
        let fraction = to_fraction(200.0, 20.0, 20_000.0, Curve::Log).unwrap();
        assert!((fraction - 1.0 / 3.0).abs() < 1e-12);
        let value = from_fraction(fraction, 20.0, 20_000.0, Curve::Log).unwrap();
        assert!((value - 200.0).abs() < 1e-9);
    }

    #[test]
    fn nudges_never_stall() {
        assert_eq!(nudge(5.0, -2.0, 0.0, 10.0, 1.0, Curve::Linear), Ok(3.0));
        // A hundredth of this travel is less than one step.
        assert_eq!(nudge(20.0, 1.0, 20.0, 20_000.0, 10.0, Curve::Log), Ok(30.0));
        assert_eq!(
            nudge(1000.0, 1.0, 20.0, 20_000.0, 1.0, Curve::Log),
            Ok(1072.0)
        );
        assert_eq!(nudge(20.0, 0.0, 20.0, 20_000.0, 10.0, Curve::Log), Ok(20.0));
    }

    #[test]
    fn keys_move_by_a_step_or_a_tenth() {
        let press = |key, step| press(key, 50.0, 0.0, 100.0, step, Curve::Linear);
        assert_eq!(press("right", 1.0), Some(Ok(51.0)));
        assert_eq!(press("down", 1.0), Some(Ok(49.0)));
        assert_eq!(press("pageup", 1.0), Some(Ok(60.0)));
        assert_eq!(press("pagedown", 50.0), Some(Ok(0.0)));
        assert_eq!(press("home", 1.0), Some(Ok(0.0)));
        assert_eq!(press("end", 1.0), Some(Ok(100.0)));
        assert_eq!(press("a", 1.0), None);
    }

    #[test]
    fn keys_slide_by_a_step_or_a_tenth() {
        let press = |key| slide(key, 24.0, 0.0, 60.0, 1.0).map(Result::unwrap);
        assert_eq!(press("left"), Some(23.0));
        assert_eq!(press("up"), Some(25.0));
        assert_eq!(press("pageup"), Some(30.0));
        assert_eq!(press("end"), Some(60.0));
        assert_eq!(press("a"), None);
        assert_eq!(slide("pagedown", 5.0, 0.0, 5.0, 1.0), Some(Ok(4.0)));
        assert_eq!(slide("right", 3.0, 3.0, 3.0, 1.0), Some(Ok(3.0)));
    }

    #[test]
    fn lengths_are_whole_pixels() {
        assert_eq!(pixels(180.6, 24.0), Ok(181.0));
        assert_eq!(pixels(3.0, 24.0), Ok(24.0));
    }
}
