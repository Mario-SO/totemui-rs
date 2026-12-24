//! Numbers as text, the way the original prints them.

use std::rc::Rc;

/// Turns a number into text.
pub(crate) type Format = Rc<dyn Fn(f64) -> String>;

/// A number at its shortest: `70`, `0.72`, `1e21`. Zero has no sign.
pub(crate) fn text(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let size = value.abs();
    if value.is_finite() && !(1e-6..1e21).contains(&size) {
        let text = format!("{value:e}");
        return if size < 1.0 {
            text
        } else {
            text.replace('e', "e+")
        };
    }
    value.to_string()
}

/// Round to 15 significant digits, which hides the error that arithmetic adds in the last two.
pub(crate) fn tidy(value: f64) -> f64 {
    format!("{value:.14e}").parse().unwrap_or(value)
}

/// Digits after the decimal point. Negative for a value in scientific notation, such as `1e+21`.
pub(crate) fn places(value: f64) -> i32 {
    let text = text(value);
    let (digits, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let decimals = digits
        .split_once('.')
        .map_or_default(|(_, tail)| tail.len());
    decimals as i32 - exponent.parse::<i32>().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_like_the_original() {
        for (value, expected) in [
            (70.0, "70"),
            (0.72, "0.72"),
            (-0.0, "0"),
            (1e21, "1e+21"),
            (1.5e-7, "1.5e-7"),
            (f64::NAN, "NaN"),
        ] {
            assert_eq!(text(value), expected);
        }
    }

    #[test]
    fn tidies_floating_point_error() {
        assert_eq!(tidy(0.1 + 0.2), 0.3);
        assert_eq!(tidy(70.0), 70.0);
    }

    #[test]
    fn counts_decimal_places() {
        assert_eq!(places(0.25), 2);
        assert_eq!(places(3.0), 0);
        assert_eq!(places(1.5e-7), 8);
        assert_eq!(places(1e21), -21);
    }
}
