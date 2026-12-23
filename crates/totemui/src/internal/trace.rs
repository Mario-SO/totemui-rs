//! Samples drawn as whole pixels.

use crate::types::RangeError;

/// How samples join up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Plot {
    /// Straight segments.
    #[default]
    Line,
    /// Each sample holds until the next.
    Stepped,
    /// A bar from the floor to each sample.
    Bars,
    /// Straight segments over a dithered fill.
    Filled,
}

/// A sample and the pixel it landed on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sample {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) value: f64,
}

/// One pixel column of a trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Column {
    pub(crate) x: i32,
    pub(crate) top: i32,
    /// Exclusive.
    pub(crate) bottom: i32,
    /// Where the dither below the trace starts. It runs to the row above the floor.
    pub(crate) fill: Option<i32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Trace {
    pub(crate) columns: Vec<Column>,
    pub(crate) low: Option<Sample>,
    pub(crate) high: Option<Sample>,
    pub(crate) latest: Option<Sample>,
    /// Finite samples. The rest leave no mark.
    pub(crate) count: usize,
}

/// Round halves up, so that a trace does not depend on the sign of its slope.
pub(crate) fn round(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

/// Project samples onto a plot of `width` by `height` pixels.
///
/// A connected trace occupies one vertical interval in each column, even when many samples land
/// on the same one, so both ends of every spike survive.
pub(crate) fn project(
    samples: &[f64],
    plot: Plot,
    min: f64,
    max: f64,
    width: i32,
    height: i32,
) -> Result<Trace, RangeError> {
    if !(min.is_finite() && max.is_finite() && min < max) {
        return Err(RangeError::new(
            "A plot requires finite bounds with min < max",
        ));
    }
    let mut spans: Vec<Option<(i32, i32)>> = vec![None; width as usize];
    let mut fills: Vec<Option<i32>> = vec![None; width as usize];
    let mut mark = |x: i32, y: i32| {
        if let Some(span) = spans.get_mut(x as usize) {
            let (top, bottom) = span.unwrap_or((y, y));
            *span = Some((top.min(y), bottom.max(y)));
        }
    };

    let mut trace = Trace::default();
    let room = f64::from(width - 3);
    let spacing = if samples.len() > 1 {
        room / (samples.len() - 1) as f64
    } else {
        room
    };
    for (index, &value) in samples.iter().enumerate() {
        if !value.is_finite() {
            continue;
        }
        trace.count += 1;
        let x = if samples.len() == 1 {
            width - 2
        } else {
            1 + round(index as f64 * spacing)
        };
        let fraction = ((value - min) / (max - min)).clamp(0.0, 1.0);
        let y = round(f64::from(height - 4) - fraction * f64::from(height - 7));
        let sample = Sample { x, y, value };
        if trace.low.is_none_or(|low| value < low.value) {
            trace.low = Some(sample);
        }
        if trace.high.is_none_or(|high| value > high.value) {
            trace.high = Some(sample);
        }

        mark(x, y);
        if plot == Plot::Bars {
            if spacing >= 4.0 {
                mark(x - 1, y);
                mark(x + 1, y);
            }
        } else if let Some(last) = trace.latest {
            let (dx, dy) = (x - last.x, y - last.y);
            if plot == Plot::Stepped {
                for column in last.x + 1..=x {
                    mark(column, last.y);
                }
            } else {
                // Round distance along the dominant axis, breaking ties toward the next point.
                let steps = dx.max(dy.abs());
                for step in 1..steps {
                    let along = f64::from(step) / f64::from(steps);
                    mark(
                        last.x + round(along * f64::from(dx)),
                        last.y + dy.signum() * round(along * f64::from(dy.abs())),
                    );
                }
                if plot == Plot::Filled {
                    for step in 0..dx {
                        let y = f64::from(last.y) + f64::from(step) * f64::from(dy) / f64::from(dx);
                        fills[(last.x + step) as usize] = Some(round(y) + 2);
                    }
                }
            }
        }
        trace.latest = Some(sample);
    }

    trace.columns = spans
        .into_iter()
        .zip(fills)
        .enumerate()
        .filter_map(|(x, (span, fill))| {
            let (top, bottom) = span?;
            Some(Column {
                x: x as i32,
                top,
                bottom: if plot == Plot::Bars {
                    height - 1
                } else {
                    bottom + 1
                },
                fill: fill.filter(|&fill| fill < height - 1),
            })
        })
        .collect();
    Ok(trace)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plot(samples: &[f64], plot: Plot) -> Trace {
        project(samples, plot, 0.0, 100.0, 23, 17).unwrap()
    }

    #[test]
    fn spans_the_plot_and_clamps() {
        let trace = plot(&[0.0, 50.0, 900.0], Plot::Line);
        assert_eq!(
            trace.low.unwrap(),
            Sample {
                x: 1,
                y: 13,
                value: 0.0
            }
        );
        assert_eq!(
            trace.high.unwrap(),
            Sample {
                x: 21,
                y: 3,
                value: 900.0
            }
        );
        assert_eq!(trace.latest, trace.high);
        assert_eq!(trace.columns.len(), 21);
    }

    #[test]
    fn leaves_no_gap_in_a_steep_line() {
        let trace = plot(&[0.0, 100.0, 0.0, 100.0], Plot::Line);
        for pair in trace.columns.windows(2) {
            assert!(pair[0].top <= pair[1].bottom && pair[1].top <= pair[0].bottom);
        }
    }

    #[test]
    fn stands_bars_on_the_floor() {
        let trace = plot(&[20.0, 80.0], Plot::Bars);
        assert!(trace.columns.iter().all(|column| column.bottom == 16));
        assert_eq!(trace.columns.len(), 6);
    }

    #[test]
    fn fills_under_the_line_only() {
        assert!(plot(&[90.0, 90.0], Plot::Filled).columns[0].fill.is_some());
        assert!(plot(&[90.0, 90.0], Plot::Line).columns[0].fill.is_none());
    }

    #[test]
    fn skips_what_it_cannot_draw() {
        let trace = plot(&[f64::NAN, 10.0, f64::INFINITY], Plot::Line);
        assert_eq!(trace.count, 1);
        assert_eq!(trace.low, trace.latest);
        assert_eq!(plot(&[], Plot::Line), Trace::default());
        assert!(project(&[1.0], Plot::Line, 1.0, 1.0, 20, 20).is_err());
    }
}
