//! What the sector map draws over its scope.

use gpui::{
    AnyElement, App, Bounds, Hsla, IntoElement, ParentElement, Pixels, Styled, Window, canvas, div,
    fill, point, prelude::FluentBuilder, px, size,
};
use totemui::{
    Callout, CalloutAccent, CalloutOm, DataTag, DataTagState, Marker, MarkerShape, ScopePlot,
    Theme, Tone,
};

use super::airspace::{Airspace, Target, degrees};

/// The airway across the sector.
const CORRIDOR: [(f64, f64); 4] = [(-64.0, -21.0), (-64.0, -11.0), (64.0, 29.0), (64.0, 19.0)];

type Place = gpui::Point<Pixels>;

/// A line one pixel wide.
struct Line {
    from: Place,
    to: Place,
    color: Hsla,
    /// How many pixels it draws, and how many it leaves out.
    dash: Option<(usize, usize)>,
}

/// The whole pixels from one place to another, both included.
fn pixels(from: Place, to: Place) -> Vec<(i32, i32)> {
    let whole = |place: Place| (f32::from(place.x).round(), f32::from(place.y).round());
    let ((x, y), (to_x, to_y)) = (whole(from), whole(to));
    let (across, down) = (to_x - x, to_y - y);
    let steps = across.abs().max(down.abs());
    (0..=steps as i32)
        .map(|step| {
            let part = step as f32 / steps.max(1.0);
            let at = |start: f32, length: f32| (start + length * part).round() as i32;
            (at(x, across), at(y, down))
        })
        .collect()
}

impl Line {
    fn paint(&self, origin: Place, window: &mut Window) {
        for (index, (x, y)) in pixels(self.from, self.to).into_iter().enumerate() {
            if self.dash.is_some_and(|(on, off)| index % (on + off) >= on) {
                continue;
            }
            let corner = point(px(x as f32), px(y as f32));
            let pixel = Bounds::new(origin + corner, size(px(1.0), px(1.0)));
            window.paint_quad(fill(pixel, self.color));
        }
    }
}

fn lines(airspace: &Airspace, plot: &ScopePlot, theme: &Theme) -> Vec<Line> {
    let mut lines = Vec::new();
    if airspace.corridor {
        for index in 0..CORRIDOR.len() {
            lines.push(Line {
                from: plot.project(CORRIDOR[index]),
                to: plot.project(CORRIDOR[(index + 1) % CORRIDOR.len()]),
                color: theme.line,
                dash: Some((2, 2)),
            });
        }
    }
    let current = airspace.current();
    for target in &airspace.targets {
        let from = plot.project(target.at);
        let (east, north) = target.direction();
        let along = |part: f64| px((part * target.speed / 12.0) as f32);
        lines.push(Line {
            from,
            to: from + point(along(east), along(-north)),
            color: if airspace.dimmed(target) {
                theme.line
            } else if target.id == current.id {
                theme.pink
            } else {
                theme.muted
            },
            dash: None,
        });
    }
    for (a, b) in airspace.conflicts() {
        lines.push(Line {
            from: plot.project(a.at),
            to: plot.project(b.at),
            color: theme.red,
            dash: Some((1, 2)),
        });
    }
    let here = plot.project(current.at);
    lines.push(Line {
        from: here + point(px(4.0), px(4.0)),
        to: here + point(px(18.0), px(18.0)),
        color: theme.paper,
        dash: None,
    });
    if airspace.vector {
        lines.push(Line {
            from: here,
            to: plot.project(airspace.cursor),
            color: theme.blue,
            dash: Some((2, 2)),
        });
    }
    lines
}

fn tag(target: &Target, conflicted: bool, plot: &ScopePlot) -> impl IntoElement {
    let at = plot.project(target.at);
    let side = px(plot.size);
    let tag = DataTag::new(target.id)
        .value(level(target))
        .state(if conflicted {
            DataTagState::Selected
        } else {
            DataTagState::Idle
        });
    div()
        .absolute()
        .top(at.y.round() - px(17.0))
        .map(|tag| {
            if at.x > side - px(64.0) {
                tag.right(side - at.x.round() + px(10.0))
            } else {
                tag.left(at.x.round() + px(6.0))
            }
        })
        .child(tag)
}

/// An altitude as pilots say it.
pub fn level(target: &Target) -> String {
    format!("FL{}", target.altitude.round())
}

fn callout(target: &Target, plot: &ScopePlot) -> impl IntoElement {
    let at = plot.project(target.at);
    let state = if target.holds {
        "HOLD"
    } else if target.handed {
        "HDOF"
    } else {
        "S12"
    };
    let callout = Callout::new(
        format!("{} {}", target.id, target.squawk),
        format!("{} {}", level(target), degrees(target.heading)),
    )
    .third(format!("{}KT {state}", target.speed))
    .accent(CalloutAccent::Signal)
    .om(CalloutOm::new().third(true));
    div()
        .absolute()
        .left((at.x.round() + px(18.0)).min(px(plot.size - 70.0)))
        .top((at.y.round() + px(18.0)).min(px(plot.size - 40.0)))
        .child(callout)
}

fn alert(a: &Target, b: &Target, plot: &ScopePlot) -> impl IntoElement {
    let at = plot.project(a.at);
    let left = at.x.round() - px(30.0);
    div()
        .absolute()
        .left(left.min(px(plot.size - 66.0)).max(px(2.0)))
        .top((at.y.round() - px(40.0)).max(px(2.0)))
        .child(
            Callout::new("CONFLICT", format!("{} {}", a.id, b.id)).accent(CalloutAccent::Secondary),
        )
}

/// Everything over the scope: headings, the corridor, tags and warnings.
pub fn overlay(airspace: &Airspace, plot: &ScopePlot, cx: &App) -> AnyElement {
    let lines = lines(airspace, plot, &Theme::of(cx));
    let lines = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            for line in &lines {
                line.paint(bounds.origin, window);
            }
        },
    );
    let conflicts = airspace.conflicts();
    let conflicted = |target: &Target| {
        conflicts
            .iter()
            .any(|(a, b)| a.id == target.id || b.id == target.id)
    };
    let current = airspace.current();
    let tags = airspace.targets.iter().filter(|target| {
        airspace.transponder && target.id != current.id && !airspace.dimmed(target)
    });
    let warning = conflicts.first().filter(|_| airspace.alerts);
    let aim = plot.project(airspace.cursor);
    div()
        .relative()
        .size(px(plot.size))
        .child(lines.absolute().inset_0())
        .children(tags.map(|target| tag(target, conflicted(target), plot)))
        .child(
            div()
                .absolute()
                .left(aim.x.round() - px(5.0))
                .top(aim.y.round() - px(5.0))
                .child(Marker::new(MarkerShape::Plus).tone(Tone::Blue)),
        )
        .child(callout(current, plot))
        .children(warning.map(|(a, b)| alert(a, b, plot)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_run_from_end_to_end_without_gaps() {
        let at = |x, y| point(px(x), px(y));
        assert_eq!(pixels(at(1.0, 1.0), at(1.0, 1.0)), [(1, 1)]);
        let line = pixels(at(0.0, 0.0), at(5.0, -2.0));
        assert_eq!((line[0], line[5], line.len()), ((0, 0), (5, -2), 6));
        let near = |pair: &[(i32, i32)]| {
            pair[0].0.abs_diff(pair[1].0) <= 1 && pair[0].1.abs_diff(pair[1].1) <= 1
        };
        assert!(line.windows(2).all(near));
    }
}
