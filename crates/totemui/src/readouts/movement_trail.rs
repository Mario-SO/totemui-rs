use std::rc::Rc;

use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Role, Styled, Window, div, prelude::FluentBuilder,
    px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::Part;
use crate::internal::pixels::drawing;
use crate::internal::position::{PAD_RANGE, PLOT_SIZE, Pixel, project, trace};
use crate::internal::range::{expect, pixels};
use crate::readouts::grid::draw_mark;
use crate::readouts::{Grid, Marker, MarkerShape};
use crate::theme::Theme;
use crate::types::{AxisRange, Point, RangeError};

/// How a [`MovementTrail`] draws its path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MovementTrailPath {
    /// Fainter the older it is.
    #[default]
    Fading,
    /// Equally bright all along.
    Solid,
}

/// What a [`MovementTrail`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct MovementTrailReading {
    /// The positions, oldest first.
    pub points: Rc<[Point]>,
    /// How the path is drawn.
    pub path: MovementTrailPath,
    /// The values from left to right.
    pub x_range: AxisRange,
    /// The values from bottom to top.
    pub y_range: AxisRange,
    /// The position before the latest one.
    pub previous: Option<Point>,
    /// The latest position.
    pub latest: Option<Point>,
}

/// The optional parts of a [`MovementTrail`]. It marks its points and the previous position
/// unless told otherwise.
pub struct MovementTrailOm {
    grid: Part<MovementTrailReading, Grid>,
    points: Option<bool>,
    previous: Part<MovementTrailReading, Marker>,
}

impl Default for MovementTrailOm {
    fn default() -> Self {
        Self {
            grid: Part::default(),
            points: None,
            previous: true.into(),
        }
    }
}

impl MovementTrailOm {
    /// Points and the previous position.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().points(false).previous(false)
    }

    /// Lay a grid under the path. It has no center unless you ask for one.
    pub fn grid(mut self, grid: impl Into<Part<MovementTrailReading, Grid>>) -> Self {
        self.grid = grid.into();
        self
    }

    /// Mark each point of the path.
    pub fn points(mut self, points: bool) -> Self {
        self.points = Some(points);
        self
    }

    /// Mark the position before the latest one.
    pub fn previous(mut self, previous: impl Into<Part<MovementTrailReading, Marker>>) -> Self {
        self.previous = previous.into();
        self
    }
}

/// Where something has been in a plane.
///
/// ```
/// use totemui::{MovementTrail, MovementTrailOm, Point};
///
/// let points = [(-46.0, -26.0), (-14.0, -1.0), (13.0, -20.0)].map(Point::from);
/// let trail = MovementTrail::new(points).om(MovementTrailOm::new().grid(true));
/// ```
///
/// # Panics
///
/// If the size or a coordinate is not finite, or a range is empty.
#[derive(IntoElement)]
pub struct MovementTrail {
    points: Rc<[Point]>,
    path: MovementTrailPath,
    x_range: AxisRange,
    y_range: AxisRange,
    size: f32,
    om: MovementTrailOm,
    shell: Shell<MovementTrailReading>,
}

impl MovementTrail {
    /// A path through `points`, oldest first, in a plane from -64 to 64 each way.
    pub fn new(points: impl Into<Rc<[Point]>>) -> Self {
        Self {
            points: points.into(),
            path: MovementTrailPath::Fading,
            x_range: PAD_RANGE,
            y_range: PAD_RANGE,
            size: PLOT_SIZE as f32,
            om: MovementTrailOm::new(),
            shell: Shell::default(),
        }
    }

    /// How to draw the path.
    pub fn path(mut self, path: MovementTrailPath) -> Self {
        self.path = path;
        self
    }

    /// The values from left to right.
    pub fn x_range(mut self, range: AxisRange) -> Self {
        self.x_range = range;
        self
    }

    /// The values from bottom to top.
    pub fn y_range(mut self, range: AxisRange) -> Self {
        self.y_range = range;
        self
    }

    /// The side of the square plot in pixels. The default is 128.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: MovementTrailOm) -> Self {
        self.om = om;
        self
    }

    /// Whether to mark the points of a trail that does not say.
    pub(crate) fn points_or(mut self, points: bool) -> Self {
        self.om.points.get_or_insert(points);
        self
    }

    /// End the trail at `point`, unless it does already.
    pub(crate) fn leading_to(mut self, point: Point) -> Self {
        if self.points.last() != Some(&point) {
            self.points = self.points.iter().copied().chain([point]).collect();
        }
        self
    }

    fn project(&self, side: f32) -> Result<Vec<Pixel>, RangeError> {
        self.points
            .iter()
            .map(|&point| project(point, self.x_range, self.y_range, side as i32))
            .collect()
    }
}

/// How opaque a segment is, from the oldest to the latest. Tuned by eye, on top of the even fade
/// of the samples.
const RAMP: [f32; 17] = [
    0.16, 0.19, 0.23, 0.27, 0.32, 0.36, 0.41, 0.46, 0.52, 0.57, 0.63, 0.69, 0.75, 0.81, 0.87, 0.93,
    1.0,
];

fn opacity(fraction: f32) -> f32 {
    let position = fraction * (RAMP.len() - 1) as f32;
    let (low, high) = (position.floor(), position.ceil());
    let from = RAMP[low as usize];
    from + (RAMP[high as usize] - from) * (position - low)
}

/// How recent a segment is, from 0 to 1.
fn recency(index: usize, count: usize, path: MovementTrailPath) -> f32 {
    if path == MovementTrailPath::Solid || count == 1 {
        1.0
    } else {
        index as f32 / (count - 1) as f32
    }
}

impl MovementTrailReading {
    fn describe(&self) -> String {
        self.latest.map_or_else(
            || "Movement trail, no samples".into(),
            |Point { x, y }| {
                let (x, y) = (number::text(x), number::text(y));
                let count = self.points.len();
                format!("Movement trail, {count} samples, latest X {x}, Y {y}")
            },
        )
    }
}

impl Regions for MovementTrail {
    type Reading = MovementTrailReading;

    fn shell(&mut self) -> &mut Shell<MovementTrailReading> {
        &mut self.shell
    }
}

impl Readout for MovementTrail {}

impl RenderOnce for MovementTrail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let side = expect("MovementTrail", pixels(self.size, 32.0));
        let path = expect("MovementTrail", self.project(side));
        let (x_range, y_range) = (self.x_range, self.y_range);
        let before_last = self.points.len().checked_sub(2);
        let reading = MovementTrailReading {
            previous: before_last.map(|index| self.points[index]),
            latest: self.points.last().copied(),
            points: self.points,
            path: self.path,
            x_range,
            y_range,
        };
        let om = self.om;
        let latest = path.last().copied();
        let prior = before_last.map(|index| path[index]);

        let backdrop = |grid: Grid| {
            grid.center_or(false)
                .unmarked()
                .backdrop(x_range, y_range, side)
        };
        let grid = om
            .grid
            .render_with(&reading, Grid::new, backdrop, window, cx);
        let previous = prior.and_then(|prior| {
            let marker = || Marker::new(MarkerShape::Outline);
            let mark = om.previous.render(&reading, marker, window, cx)?;
            // Centered on the point, whatever the size of what is drawn there.
            Some(
                div()
                    .absolute()
                    .left(px(prior.x as f32))
                    .top(px(prior.y as f32))
                    .size_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().flex_none().child(mark)),
            )
        });

        let (color, dot, points) = (
            match reading.path {
                MovementTrailPath::Fading => theme.green,
                MovementTrailPath::Solid => theme.blue,
            },
            theme.paper,
            om.points.unwrap_or(true),
        );
        let style = reading.path;
        let trail = drawing(side, side, move |pen, _| {
            let count = path.len().saturating_sub(1);
            for (index, segment) in path.windows(2).enumerate() {
                let color = color.opacity(opacity(recency(index, count, style)));
                trace(segment, |Pixel { x, y }, _| {
                    pen.rect(x as f32, y as f32, 1.0, 1.0, color);
                });
            }
            if points {
                for (index, start) in path.iter().take(count).enumerate() {
                    let color = dot.opacity(0.2 + 0.8 * recency(index, count, style));
                    let (x, y) = ((start.x - 1) as f32, (start.y - 1) as f32);
                    pen.rect(x, y, 3.0, 3.0, color);
                }
            }
        });
        let end = latest.map(|latest| {
            drawing(side, side, move |pen, _| {
                draw_mark(pen, latest, MarkerShape::Square, dot);
            })
        });

        let core = div()
            .relative()
            .flex_none()
            .size(px(side))
            .overflow_hidden()
            .when_some(grid, |plot, grid| {
                plot.child(div().absolute().inset_0().child(grid))
            })
            .child(trail.absolute().inset_0())
            .children(previous)
            .children(end.map(|end| end.absolute().inset_0()));
        let announcement = Announcement::new(Role::Image, reading.describe());
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_from_the_oldest_segment_to_the_latest() {
        assert_eq!(opacity(0.0), 0.16);
        assert_eq!(opacity(1.0), 1.0);
        assert!((opacity(0.5 / 16.0) - 0.175).abs() < 1e-6);
        let fading = |index| recency(index, 5, MovementTrailPath::Fading);
        assert_eq!([fading(0), fading(2), fading(4)], [0.0, 0.5, 1.0]);
    }

    #[test]
    fn a_solid_or_single_segment_does_not_fade() {
        assert_eq!(recency(0, 5, MovementTrailPath::Solid), 1.0);
        assert_eq!(recency(0, 1, MovementTrailPath::Fading), 1.0);
    }

    #[test]
    fn leads_to_a_point_once() {
        let trail = MovementTrail::new([Point::new(0.0, 5.0)]);
        let trail = trail.leading_to(Point::new(12.0, 5.0));
        assert_eq!(trail.points.len(), 2);
        assert_eq!(trail.leading_to(Point::new(12.0, 5.0)).points.len(), 2);
    }
}
