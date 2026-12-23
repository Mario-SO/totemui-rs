use std::rc::Rc;

use gpui::{
    AnyElement, App, Hsla, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::FluentBuilder, px,
};

use crate::internal::art;
use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::Part;
use crate::internal::pixels::{Pen, Turn, drawing};
use crate::internal::position::{PLOT_SIZE, Pixel, project, trace};
use crate::internal::range::{expect, pixels};
use crate::readouts::{Label, MarkerShape, Treatment, Value, ValueOm};
use crate::theme::Theme;
use crate::types::{AxisRange, Point, RangeError, Tone};

/// How a [`Grid`] divides its plane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridSystem {
    /// Columns and rows, read as X and Y.
    #[default]
    Cartesian,
    /// Rings, read as a radius and an angle in degrees.
    Polar,
}

/// What a [`Grid`] shows of its point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridDisplay {
    /// The plot.
    #[default]
    Grid,
    /// Its coordinates. Needs a point.
    Coordinates,
    /// The plot, and the coordinates beside it.
    Both,
}

/// Which distance a [`Grid`] measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GridDistance {
    /// From the origin to the point.
    Radius,
    /// From the previous point to the point.
    Travel,
}

/// The names in the corners of a [`Grid`]. They are `02`, `01`, `03` and `04` unless you say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridQuadrants {
    upper_left: SharedString,
    upper_right: SharedString,
    lower_left: SharedString,
    lower_right: SharedString,
}

impl Default for GridQuadrants {
    fn default() -> Self {
        Self {
            upper_left: "02".into(),
            upper_right: "01".into(),
            lower_left: "03".into(),
            lower_right: "04".into(),
        }
    }
}

impl GridQuadrants {
    /// Name the upper left corner.
    pub fn upper_left(mut self, name: impl Into<SharedString>) -> Self {
        self.upper_left = name.into();
        self
    }

    /// Name the upper right corner.
    pub fn upper_right(mut self, name: impl Into<SharedString>) -> Self {
        self.upper_right = name.into();
        self
    }

    /// Name the lower left corner.
    pub fn lower_left(mut self, name: impl Into<SharedString>) -> Self {
        self.lower_left = name.into();
        self
    }

    /// Name the lower right corner.
    pub fn lower_right(mut self, name: impl Into<SharedString>) -> Self {
        self.lower_right = name.into();
        self
    }

    fn draw(self) -> impl IntoElement {
        let column = |upper, upper_tone, lower, lower_tone| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .justify_between()
                .child(Label::new(upper).tone(upper_tone).inside())
                .child(Label::new(lower).tone(lower_tone).inside())
        };
        div()
            .size_full()
            .flex()
            .justify_between()
            .child(column(
                self.upper_left,
                Tone::Pink,
                self.lower_left,
                Tone::Red,
            ))
            .child(column(
                self.upper_right,
                Tone::Blue,
                self.lower_right,
                Tone::Green,
            ))
    }
}

/// What a [`Grid`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct GridReading {
    /// What it shows of its point.
    pub display: GridDisplay,
    /// How it divides the plane.
    pub system: GridSystem,
    /// The values from left to right.
    pub x_range: AxisRange,
    /// The values from bottom to top.
    pub y_range: AxisRange,
    /// The point.
    pub point: Option<Point>,
    /// Where the point was before.
    pub previous: Option<Point>,
    /// The way the point took, oldest first.
    pub trail: Option<Rc<[Point]>>,
    /// How far the point is from the origin.
    pub radius: Option<f64>,
    /// The direction from the origin to the point, in degrees counterclockwise from the right.
    pub angle: Option<f64>,
    /// How far the point is from the previous one.
    pub travel: Option<f64>,
}

/// The optional parts of a [`Grid`]. It has axes, a center and divisions unless told otherwise.
pub struct GridOm {
    axes: bool,
    center: Option<bool>,
    divisions: bool,
    quadrants: Part<GridReading, GridQuadrants>,
    point: bool,
    previous: bool,
    distance: Option<GridDistance>,
    trail: Option<bool>,
    system: bool,
}

impl Default for GridOm {
    fn default() -> Self {
        Self {
            axes: true,
            center: None,
            divisions: true,
            quadrants: Part::default(),
            point: false,
            previous: false,
            distance: None,
            trail: None,
            system: false,
        }
    }
}

impl GridOm {
    /// Axes, a center and divisions.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new()
            .axes(false)
            .center(false)
            .divisions(false)
            .trail(false)
    }

    /// Draw a line through the middle each way.
    pub fn axes(mut self, axes: bool) -> Self {
        self.axes = axes;
        self
    }

    /// Mark the middle.
    pub fn center(mut self, center: bool) -> Self {
        self.center = Some(center);
        self
    }

    /// Draw a dotted line at every eighth, or the rings of a polar grid.
    pub fn divisions(mut self, divisions: bool) -> Self {
        self.divisions = divisions;
        self
    }

    /// Name the corners.
    pub fn quadrants(mut self, quadrants: impl Into<Part<GridReading, GridQuadrants>>) -> Self {
        self.quadrants = quadrants.into();
        self
    }

    /// Mark the point.
    pub fn point(mut self, point: bool) -> Self {
        self.point = point;
        self
    }

    /// Mark the previous point, and show its coordinates.
    pub fn previous(mut self, previous: bool) -> Self {
        self.previous = previous;
        self
    }

    /// Show a distance below the coordinates.
    pub fn distance(mut self, distance: impl Into<Option<GridDistance>>) -> Self {
        self.distance = distance.into();
        self
    }

    /// Draw the way from the previous point to the point. A grid that has a trail draws that one,
    /// unless this is `false`.
    pub fn trail(mut self, trail: bool) -> Self {
        self.trail = Some(trail);
        self
    }

    /// Name the system above the coordinates, in a grid that shows both.
    pub fn system(mut self, system: bool) -> Self {
        self.system = system;
        self
    }
}

/// A plane, and a point in it.
///
/// ```
/// use totemui::{Grid, GridDisplay, GridOm, GridSystem};
///
/// let bearing = Grid::new()
///     .system(GridSystem::Polar)
///     .display(GridDisplay::Both)
///     .point((12.0, 5.0))
///     .om(GridOm::new().point(true).system(true));
/// ```
///
/// # Panics
///
/// If the size or a coordinate is not finite, or a range is empty.
#[derive(IntoElement)]
pub struct Grid {
    system: GridSystem,
    display: GridDisplay,
    x_range: AxisRange,
    y_range: AxisRange,
    point: Option<Point>,
    previous: Option<Point>,
    trail: Option<Rc<[Point]>>,
    size: f32,
    om: GridOm,
    shell: Shell<GridReading>,
}

impl Default for Grid {
    fn default() -> Self {
        Self::new()
    }
}

impl Grid {
    /// An empty plane from -16 to 16 each way.
    pub fn new() -> Self {
        const RANGE: AxisRange = AxisRange::new(-16.0, 16.0);
        Self {
            system: GridSystem::Cartesian,
            display: GridDisplay::Grid,
            x_range: RANGE,
            y_range: RANGE,
            point: None,
            previous: None,
            trail: None,
            size: PLOT_SIZE as f32,
            om: GridOm::new(),
            shell: Shell::default(),
        }
    }

    /// How it divides the plane.
    pub fn system(mut self, system: GridSystem) -> Self {
        self.system = system;
        self
    }

    /// What to show of the point.
    pub fn display(mut self, display: GridDisplay) -> Self {
        self.display = display;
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

    /// The point. [`GridOm::point`] marks it on the plot.
    pub fn point(mut self, point: impl Into<Point>) -> Self {
        self.point = Some(point.into());
        self
    }

    /// Where the point was before. [`GridOm::previous`] marks it on the plot.
    pub fn previous(mut self, previous: impl Into<Point>) -> Self {
        self.previous = Some(previous.into());
        self
    }

    /// The way the point took, oldest first.
    pub fn trail(mut self, trail: impl Into<Rc<[Point]>>) -> Self {
        self.trail = Some(trail.into());
        self
    }

    /// The side of the square plot in pixels. The default is 128.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: GridOm) -> Self {
        self.om = om;
        self
    }

    /// Lay the plot under something that has these ranges and this size.
    pub(crate) fn backdrop(mut self, x_range: AxisRange, y_range: AxisRange, size: f32) -> Self {
        self.display = GridDisplay::Grid;
        (self.x_range, self.y_range, self.size) = (x_range, y_range, size);
        self
    }

    /// Take away everything but the plane itself.
    pub(crate) fn unmarked(mut self) -> Self {
        (self.point, self.previous, self.trail) = (None, None, None);
        self
    }

    /// Whether to mark the center of a grid that does not say.
    pub(crate) fn center_or(mut self, center: bool) -> Self {
        self.om.center.get_or_insert(center);
        self
    }
}

/// The distance and the direction of a point from the origin.
fn polar(Point { x, y }: Point) -> (f64, f64) {
    (x.hypot(y), y.atan2(x).to_degrees())
}

/// A coordinate to two decimals at most, with two digits at least.
fn format(value: f64) -> String {
    let size = value.abs();
    // Halves go up, away from zero. They are exact only where eighths are.
    let half = (size * 8.0) % 2.0 == 1.0;
    let rounded: f64 = format!("{:.2}", if half { size + 0.001 } else { size })
        .parse()
        .unwrap_or(size);
    let sign = if value < 0.0 && rounded > 0.0 {
        "-"
    } else {
        ""
    };
    format!("{sign}{:0>2}", number::text(rounded))
}

/// Dotted lines at each eighth, leaving the middle to the axes. Dots fall on every fourth pixel.
fn draw_divisions(pen: &mut Pen, side: f32, color: Hsla) {
    for eighth in [1.0, 2.0, 3.0, 5.0, 6.0, 7.0] {
        let line = (eighth * side / 8.0).round();
        for dot in (4..side as usize - 3).step_by(4) {
            pen.rect(line, dot as f32, 1.0, 1.0, color);
            pen.rect(dot as f32, line, 1.0, 1.0, color);
        }
    }
}

/// The outer radii of the rings of a polar grid.
fn rings(side: f32) -> [f32; 3] {
    [57.0, 38.5, 19.5].map(|radius| (radius * side / PLOT_SIZE as f32 * 2.0).round() / 2.0)
}

/// Two pixels on, two off. The way between two marks leaves room for the outline of the first.
fn draw_trail(pen: &mut Pen, path: &[Pixel], sampled: bool, color: Hsla) {
    let last = match path {
        [a, b] if !sampled => (a.x - b.x).abs().max((a.y - b.y).abs()),
        _ => 0,
    };
    trace(path, |Pixel { x, y }, step| {
        let inside = sampled || (step >= 8 && (step as i32) < last - 2);
        if inside && step % 4 < 2 {
            pen.rect(x as f32, y as f32, 1.0, 1.0, color);
        }
    });
}

impl GridReading {
    fn describe(&self, om: &GridOm, samples: usize) -> String {
        let at = |Point { x, y }: Point| {
            let (x, y) = (number::text(x), number::text(y));
            format!("X {x}, Y {y}")
        };
        let system = match self.system {
            GridSystem::Cartesian => "cartesian grid",
            GridSystem::Polar => "polar grid",
        };
        let point = self.point.filter(|_| om.point).map(at);
        let previous = self.previous.filter(|_| om.previous);
        let previous = previous.map(|previous| format!("previous {}", at(previous)));
        let trail = (samples > 0).then(|| format!("{samples} trail samples"));
        let parts: Vec<String> = [Some(system.into()), point, previous, trail]
            .into_iter()
            .flatten()
            .collect();
        parts.join(", ")
    }

    /// The names of the two coordinates of a point, and their values.
    fn coordinates(&self, point: Point) -> [(&'static str, String); 2] {
        match self.system {
            GridSystem::Cartesian => [("X", format(point.x)), ("Y", format(point.y))],
            GridSystem::Polar => {
                let (radius, angle) = polar(point);
                [("R", format(radius)), ("A", format(angle))]
            }
        }
    }

    fn draw_coordinates(&self, point: Point, prior: bool) -> impl IntoElement + use<> {
        let polar = self.system == GridSystem::Polar;
        let [first, second] = self.coordinates(point);
        let axis = |(name, value): (&'static str, String), unit| {
            let value = Value::new(value).treatment(Treatment::Plain);
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .child(muted(name))
                .child(value.om(ValueOm::new().unit(unit)))
        };
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .when(prior, |pair| pair.child(muted("PREV")))
            .child(axis(first, None))
            .child(axis(second, polar.then_some("°")))
    }
}

fn muted(text: &'static str) -> Label {
    Label::new(text).tone(Tone::Muted).inside()
}

impl Regions for Grid {
    type Reading = GridReading;

    fn shell(&mut self) -> &mut Shell<GridReading> {
        &mut self.shell
    }
}

impl Readout for Grid {}

/// Where the marks go on the plot, in pixels.
struct Marks {
    point: Option<Pixel>,
    previous: Option<Pixel>,
    path: Vec<Pixel>,
    /// Whether the path is the caller's trail, and not the way between the two points.
    sampled: bool,
}

impl Grid {
    fn marks(&self, side: f32) -> Result<Marks, RangeError> {
        let place = |point: Point| project(point, self.x_range, self.y_range, side as i32);
        let shown = |point: Option<Point>, on: bool| point.filter(|_| on).map(place).transpose();
        let samples = match (&self.trail, self.om.trail) {
            (_, Some(false)) => Vec::new(),
            (Some(trail), _) => trail.to_vec(),
            (None, Some(true)) => self
                .previous
                .zip(self.point)
                .map_or_else(Vec::new, |(from, to)| vec![from, to]),
            (None, None) => Vec::new(),
        };
        Ok(Marks {
            point: shown(self.point, self.om.point)?,
            previous: shown(self.previous, self.om.previous)?,
            path: samples.into_iter().map(place).collect::<Result<_, _>>()?,
            sampled: self.trail.is_some(),
        })
    }
}

impl RenderOnce for Grid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let side = expect("Grid", pixels(self.size, 32.0));
        let marks = expect("Grid", self.marks(side));
        let from_origin = self.point.map(polar);
        let reading = GridReading {
            display: self.display,
            system: self.system,
            x_range: self.x_range,
            y_range: self.y_range,
            point: self.point,
            previous: self.previous,
            trail: self.trail,
            radius: from_origin.map(|(radius, _)| radius),
            angle: from_origin.map(|(_, angle)| angle),
            travel: self
                .point
                .zip(self.previous)
                .map(|(to, from)| (to.x - from.x).hypot(to.y - from.y)),
        };
        let om = self.om;
        let polar = reading.system == GridSystem::Polar;

        let announcement = match reading.point {
            Some(point) if reading.display == GridDisplay::Coordinates => {
                let [first, second] = reading.coordinates(point);
                Announcement::text(format!(
                    "{} {}, {} {}",
                    first.0, first.1, second.0, second.1
                ))
            }
            _ => Announcement::new(Role::Image, reading.describe(&om, marks.path.len())),
        };

        let quadrants = om
            .quadrants
            .render_with(
                &reading,
                GridQuadrants::default,
                GridQuadrants::draw,
                window,
                cx,
            )
            .filter(|_| reading.display != GridDisplay::Coordinates);
        let plot = (reading.display != GridDisplay::Coordinates).then(|| {
            let (axes, divisions, center) = (om.axes, om.divisions, om.center.unwrap_or(true));
            let palette = theme.clone();
            let plane = drawing(side, side, move |pen, _| {
                let middle = (side / 2.0).round();
                if !polar {
                    pen.outline(0.0, 0.0, side, side, palette.line);
                }
                if divisions && polar {
                    for radius in rings(side) {
                        pen.circle(side / 2.0, side / 2.0, radius, palette.muted);
                    }
                } else if divisions {
                    draw_divisions(pen, side, palette.line);
                }
                if axes {
                    pen.rect(0.0, middle, side, 1.0, palette.muted);
                    pen.rect(middle, 0.0, 1.0, side, palette.muted);
                }
                if center {
                    let at = middle - 5.0;
                    pen.art(at, at, &art::MARKER_PLUS, Turn::None, palette.green);
                }
            });
            let palette = theme.clone();
            let marks = drawing(side, side, move |pen, _| {
                draw_trail(pen, &marks.path, marks.sampled, palette.green);
                for (at, shape) in [
                    (marks.previous, MarkerShape::Outline),
                    (marks.point, MarkerShape::Square),
                ] {
                    if let Some(at) = at {
                        draw_mark(pen, at, shape, palette.tone(shape.default_tone()));
                    }
                }
            });
            div()
                .relative()
                .flex_none()
                .size(px(side))
                .overflow_hidden()
                .child(plane)
                .children(quadrants.map(|quadrants| {
                    div()
                        .absolute()
                        .top(px(4.0))
                        .bottom(px(4.0))
                        .left(px(5.0))
                        .right(px(5.0))
                        .child(quadrants)
                }))
                .child(marks.absolute().inset_0())
        });

        let point = reading
            .point
            .filter(|_| reading.display != GridDisplay::Grid);
        let readings = point.map(|point| {
            let both = reading.display == GridDisplay::Both;
            let name = (both && om.system).then(|| match reading.system {
                GridSystem::Cartesian => Label::new("CARTESIAN").tone(Tone::Blue),
                GridSystem::Polar => Label::new("POLAR").tone(Tone::Green),
            });
            let previous = reading.previous.filter(|_| om.previous);
            let distance = om.distance.and_then(|distance| match distance {
                GridDistance::Radius => Some(("RADIUS", reading.radius?)),
                GridDistance::Travel => Some(("MOVED", reading.travel?)),
            });
            div()
                .relative()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(4.0))
                .when(both, |readings| {
                    readings.pt(px((side / 2.0).round() - 25.0))
                })
                .children(
                    name.map(|name| div().absolute().top(px(8.0)).left_0().child(name.inside())),
                )
                .child(reading.draw_coordinates(point, false))
                .children(previous.map(|previous| reading.draw_coordinates(previous, true)))
                .children(distance.map(|(name, distance)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(muted(name))
                        .child(Value::new(format(distance)).treatment(Treatment::Plain))
                }))
        });

        let core = div()
            .flex()
            .items_start()
            .gap(px(20.0))
            .children(plot)
            .children(readings);
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

/// Center a marker on a point of a plot.
pub(crate) fn draw_mark(pen: &mut Pen, at: Pixel, shape: MarkerShape, color: Hsla) {
    let art = shape.art();
    let place = |at: i32, size: usize| (at - size as i32 / 2) as f32;
    let (x, y) = (place(at.x, art.width()), place(at.y, art.height()));
    pen.art(x, y, art, Turn::None, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_have_two_digits_and_two_decimals() {
        for (value, expected) in [
            (5.0, "05"),
            (-5.0, "-05"),
            (12.0, "12"),
            (22.6198, "22.62"),
            (-157.3801, "-157.38"),
            (-0.001, "00"),
            (0.125, "0.13"),
            (-0.375, "-0.38"),
            (0.5, "0.5"),
        ] {
            assert_eq!(format(value), expected);
        }
    }

    #[test]
    fn angles_run_counterclockwise_from_the_right() {
        assert_eq!(polar(Point::new(3.0, 4.0)).0, 5.0);
        assert_eq!(polar(Point::new(0.0, 2.0)).1, 90.0);
        assert_eq!(polar(Point::new(-1.0, 0.0)).1, 180.0);
    }

    #[test]
    fn rings_scale_by_half_pixels() {
        assert_eq!(rings(128.0), [57.0, 38.5, 19.5]);
        assert_eq!(rings(256.0), [114.0, 77.0, 39.0]);
    }

    #[test]
    fn describes_the_marks_it_shows() {
        let grid = Grid::new().point((12.0, 5.0)).previous((0.0, 5.0));
        let reading = GridReading {
            display: grid.display,
            system: GridSystem::Polar,
            x_range: grid.x_range,
            y_range: grid.y_range,
            point: grid.point,
            previous: grid.previous,
            trail: None,
            radius: None,
            angle: None,
            travel: None,
        };
        assert_eq!(reading.describe(&GridOm::new(), 0), "polar grid");
        let om = GridOm::new().point(true).previous(true);
        assert_eq!(
            reading.describe(&om, 2),
            "polar grid, X 12, Y 5, previous X 0, Y 5, 2 trail samples"
        );
    }

    #[test]
    fn a_trail_wins_over_the_way_between_the_points() {
        let grid = |om| {
            let grid = Grid::new().point((12.0, 5.0)).previous((0.0, 5.0)).om(om);
            grid.marks(128.0).unwrap()
        };
        assert!(grid(GridOm::new()).path.is_empty());
        let marks = grid(GridOm::new().trail(true).point(true));
        assert_eq!(
            marks.path,
            [Pixel { x: 64, y: 44 }, Pixel { x: 112, y: 44 }]
        );
        assert_eq!(marks.point, Some(Pixel { x: 112, y: 44 }));
        assert_eq!(marks.previous, None);
        let trail = [(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)].map(Point::from);
        let marks = Grid::new().trail(trail).marks(128.0).unwrap();
        assert!(marks.sampled && marks.path.len() == 3);
        let quiet = Grid::new().trail(trail).om(GridOm::none());
        assert!(quiet.marks(128.0).unwrap().path.is_empty());
    }
}
