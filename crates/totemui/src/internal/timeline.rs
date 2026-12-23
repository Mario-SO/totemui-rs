//! Durations as text, and times as pixels.

use crate::types::{Interval, RangeError};

/// Minutes and seconds. The caller supplies any direction or sign.
pub(crate) fn duration_text(seconds: f64) -> Result<String, RangeError> {
    if !seconds.is_finite() {
        return Err(RangeError::new("Expected finite seconds"));
    }
    let whole = seconds.abs().floor();
    Ok(format!("{:02}:{:02}", (whole / 60.0).floor(), whole % 60.0))
}

/// Both endpoints occupy a pixel. The caller decides whether to omit offscreen events.
pub(crate) fn time_pixel(
    time: f64,
    Interval { start, end }: Interval,
    width: f32,
) -> Result<f32, RangeError> {
    if !(end > start && (end - start).is_finite() && time.is_finite()) {
        return Err(RangeError::new(
            "Expected a finite time and a positive time window",
        ));
    }
    let fraction = ((time - start) / (end - start)).clamp(0.0, 1.0);
    Ok((fraction * f64::from(width - 1.0)).round() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_minutes_and_seconds() {
        assert_eq!(duration_text(84.9).unwrap(), "01:24");
        assert_eq!(duration_text(-5.0).unwrap(), "00:05");
        assert_eq!(duration_text(6000.0).unwrap(), "100:00");
        assert!(duration_text(f64::INFINITY).is_err());
    }

    #[test]
    fn places_both_ends_on_a_pixel() {
        let window = Interval::new(0.0, 60.0);
        assert_eq!(time_pixel(0.0, window, 181.0), Ok(0.0));
        assert_eq!(time_pixel(60.0, window, 181.0), Ok(180.0));
        assert_eq!(time_pixel(99.0, window, 181.0), Ok(180.0));
        assert!(time_pixel(1.0, Interval::new(2.0, 2.0), 181.0).is_err());
    }
}
