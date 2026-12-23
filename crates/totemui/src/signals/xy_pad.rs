use std::rc::Rc;

use gpui::{
    AccessibleAction, App, Div, ElementId, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window, div, prelude::FluentBuilder, px,
};

use crate::internal::art;
use crate::internal::control::{Control, DISABLED_OPACITY, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::gesture::{Editing, Travel};
use crate::internal::part::{Part, Supplied};
use crate::internal::pixels::{Pen, Turn, drawing};
use crate::internal::pointer::{Drag, Phase, drag_sheet};
use crate::internal::position::{PAD_RANGE, PLOT_SIZE, Pixel, project, unproject};
use crate::internal::range::{expect, nudge, pixels, press, setting};
use crate::internal::state::{Handler, key, on_blur};
use crate::readouts::{Binding, Grid, GridDisplay, Label, MovementTrail};
use crate::theme::Theme;
use crate::types::{AxisRange, Curve, Edit, EditSource, Orientation, Point, RangeError, Tone};

/// What an [`XYPad`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct XYPadReading {
    /// What it sets.
    pub label: SharedString,
    /// The value.
    pub value: Point,
    /// The values from left to right.
    pub x_range: AxisRange,
    /// The values from bottom to top.
    pub y_range: AxisRange,
    /// What the horizontal axis sets.
    pub x_label: SharedString,
    /// What the vertical axis sets.
    pub y_label: SharedString,
    /// Whether a gesture is moving it.
    pub active: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of an [`XYPad`]. All are off by default.
#[derive(Default)]
pub struct XYPadOm {
    axis_labels: Part<XYPadReading, (Label, Label)>,
    grid: Part<XYPadReading, Grid>,
    coordinates: Part<XYPadReading, Grid>,
    trail: Supplied<XYPadReading, MovementTrail>,
    binding: Supplied<XYPadReading, Binding>,
}

impl XYPadOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Name the axes above the pad. [`Part::with`] receives the labels for X and for Y.
    pub fn axis_labels(mut self, labels: impl Into<Part<XYPadReading, (Label, Label)>>) -> Self {
        self.axis_labels = labels.into();
        self
    }

    /// Lay a grid under the handle.
    pub fn grid(mut self, grid: impl Into<Part<XYPadReading, Grid>>) -> Self {
        self.grid = grid.into();
        self
    }

    /// Show the coordinates as numbers.
    pub fn coordinates(mut self, coordinates: impl Into<Part<XYPadReading, Grid>>) -> Self {
        self.coordinates = coordinates.into();
        self
    }

    /// Show where the handle has been. The pad adds the current value to the end of the trail,
    /// and leaves its points unmarked unless you ask for them.
    pub fn trail(mut self, trail: impl Into<Supplied<XYPadReading, MovementTrail>>) -> Self {
        self.trail = trail.into();
        self
    }

    /// Name the control that moves it.
    pub fn binding(mut self, binding: impl Into<Supplied<XYPadReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }
}

/// Two values at once, as a point in a square.
///
/// Drag the handle. Shift makes a drag ten times finer, Escape puts the value back while a gesture
/// is going on, and a double click, Delete or Backspace restores the default value if it has one.
/// Each axis takes focus of its own, and moves by the arrow keys, Page Up, Page Down, Home and End.
///
/// ```
/// use totemui::{AxisRange, XYPad, XYPadOm};
///
/// let position = XYPad::new("position", "POSITION", (39.0, 41.0))
///     .x_label("PAN")
///     .y_label("TILT")
///     .y_range(AxisRange::new(-90.0, 90.0))
///     .default_value((0.0, 0.0))
///     .om(XYPadOm::new().axis_labels(true).grid(true).coordinates(true));
/// ```
///
/// # Panics
///
/// If a range is empty, a step does not divide its range, or a number is not finite.
#[derive(IntoElement)]
pub struct XYPad {
    id: ElementId,
    label: SharedString,
    value: Point,
    plane: Plane,
    x_label: SharedString,
    y_label: SharedString,
    default_value: Option<Point>,
    size: f32,
    disabled: bool,
    on_change: Option<Handler<Point>>,
    on_commit: Option<Handler<Edit<Point>>>,
    om: XYPadOm,
    shell: Shell<XYPadReading>,
}

impl XYPad {
    /// A pad from -64 to 64 each way in steps of 1.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<Point>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            plane: Plane {
                x: PAD_RANGE,
                y: PAD_RANGE,
            },
            x_label: "X".into(),
            y_label: "Y".into(),
            default_value: None,
            size: PLOT_SIZE as f32,
            disabled: false,
            on_change: None,
            on_commit: None,
            om: XYPadOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `value`.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&Point, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this once per gesture, when it settles on another value.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<Point>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// The values from left to right.
    pub fn x_range(mut self, range: AxisRange) -> Self {
        self.plane.x = range;
        self
    }

    /// The values from bottom to top.
    pub fn y_range(mut self, range: AxisRange) -> Self {
        self.plane.y = range;
        self
    }

    /// What the horizontal axis sets. The default is X.
    pub fn x_label(mut self, label: impl Into<SharedString>) -> Self {
        self.x_label = label.into();
        self
    }

    /// What the vertical axis sets. The default is Y.
    pub fn y_label(mut self, label: impl Into<SharedString>) -> Self {
        self.y_label = label.into();
        self
    }

    /// The value a double click, Delete or Backspace restores.
    pub fn default_value(mut self, value: impl Into<Point>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    /// The side of the square in pixels. The default is 128.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: XYPadOm) -> Self {
        self.om = om;
        self
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    X,
    Y,
}

impl Axis {
    fn of(self, point: Point) -> f64 {
        match self {
            Self::X => point.x,
            Self::Y => point.y,
        }
    }

    fn with(self, point: Point, value: f64) -> Point {
        match self {
            Self::X => Point { x: value, ..point },
            Self::Y => Point { y: value, ..point },
        }
    }
}

/// The values the handle can reach.
#[derive(Clone, Copy)]
struct Plane {
    x: AxisRange,
    y: AxisRange,
}

impl Plane {
    fn range(self, axis: Axis) -> AxisRange {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
        }
    }

    fn settle(self, Point { x, y }: Point) -> Result<Point, RangeError> {
        let settle = |value, AxisRange { min, max, step }| setting(value, min, max, step);
        Ok(Point {
            x: settle(x, self.x)?,
            y: settle(y, self.y)?,
        })
    }

    /// Where a key takes one axis of a point, if it is one that moves it.
    fn press(self, axis: Axis, key: &str, point: Point) -> Option<Result<Point, RangeError>> {
        let AxisRange { min, max, step } = self.range(axis);
        press(key, axis.of(point), min, max, step, Curve::Linear)
            .map(|value| value.map(|value| axis.with(point, value)))
    }

    fn nudge(self, axis: Axis, count: f64, point: Point) -> Result<Point, RangeError> {
        let AxisRange { min, max, step } = self.range(axis);
        nudge(axis.of(point), count, min, max, step, Curve::Linear)
            .map(|value| axis.with(point, value))
    }
}

/// A drag remembers where it is on each axis.
type Gesture = Editing<Point, (Travel, Travel)>;

/// Moves the handle and reports it.
#[derive(Clone)]
struct Handle {
    editing: Gesture,
    plane: Plane,
    /// The value as of this render, for a handler that outlives its bounds.
    shown: Point,
    default: Option<Point>,
}

impl Handle {
    fn live(&self, cx: &App) -> Point {
        let value = self.editing.get(cx);
        self.plane.settle(value).unwrap_or(self.shown)
    }

    fn restore(&self, source: EditSource, window: &mut Window, cx: &mut App) {
        if let Some(default) = self.default
            && self.editing.source(cx).is_none()
        {
            self.editing.apply(default, source, window, cx);
        }
    }

    fn drag(&self, drag: &Drag, side: f64, window: &mut Window, cx: &mut App) {
        let (editing, Plane { x, y }) = (&self.editing, self.plane);
        match drag.phase {
            Phase::Start => {
                let handle = project(self.live(cx), x, y, side as i32).unwrap_or_default();
                let start = (
                    Travel::new(drag.x, f64::from(handle.x), drag.fine),
                    Travel::new(drag.y, f64::from(handle.y), drag.fine),
                );
                editing.begin(EditSource::Pointer, Some(start), window, cx);
            }
            Phase::Move => {}
            Phase::End => {
                editing.finish(window, cx);
                if drag.clicks > 1 {
                    self.restore(EditSource::Pointer, window, cx);
                }
                return;
            }
            Phase::Lost => return editing.cancel(window, cx),
        }
        let Some(mut position) = editing.session(cx).and_then(|session| session.drag) else {
            return;
        };
        let pixel = Point {
            x: position.0.follow(drag.x, drag.fine),
            y: position.1.follow(drag.y, drag.fine),
        };
        editing.set_drag(position, cx);
        if let Ok(next) = unproject(pixel, x, y, side) {
            editing.set(next, window, cx);
        }
    }

    fn press(&self, axis: Axis, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        if !is_plain(event) {
            return;
        }
        let key = event.keystroke.key.as_str();
        let session = self.editing.session(cx);
        if key == "escape" && session.is_some() {
            self.editing.abandon(window, cx);
        } else if matches!(key, "delete" | "backspace") {
            self.restore(EditSource::Keyboard, window, cx);
        } else if let Some(next) = self.plane.press(axis, key, self.live(cx)) {
            let busy = session.is_some_and(|session| session.cancelled || session.drag.is_some());
            if let Ok(next) = next
                && !busy
            {
                self.editing.ensure(EditSource::Keyboard, window, cx);
                self.editing.set(next, window, cx);
            }
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// The invisible slider that stands for one axis. The two of them share the whole pad.
    fn slider(
        &self,
        axis: Axis,
        name: String,
        control: &Control,
        disabled: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let AxisRange { min, max, step } = self.plane.range(axis);
        let orientation = match axis {
            Axis::X => Orientation::Horizontal,
            Axis::Y => Orientation::Vertical,
        };
        let step_by = |count: f64| {
            let handle = self.clone();
            move |window: &mut Window, cx: &mut App| {
                if let Ok(next) = handle.plane.nudge(axis, count, handle.live(cx)) {
                    let source = EditSource::Keyboard;
                    handle.editing.apply(next, source, window, cx);
                }
            }
        };
        let (more, less) = (step_by(1.0), step_by(-1.0));
        let (pressed, released) = (self.clone(), self.clone());
        control
            .attach(div().absolute().inset_0(), cx)
            .role(Role::Slider)
            .aria_label(name)
            .aria_orientation(orientation.into())
            .aria_numeric_value(axis.of(self.shown))
            .aria_min_numeric_value(min)
            .aria_max_numeric_value(max)
            .aria_numeric_value_step(step)
            .when(!disabled, |slider| {
                slider
                    .on_key_down(move |event, window, cx| pressed.press(axis, event, window, cx))
                    .on_key_up(move |event, window, cx| {
                        let Handle {
                            editing,
                            plane,
                            shown,
                            ..
                        } = &released;
                        let moves = plane.press(axis, &event.keystroke.key, *shown).is_some();
                        if moves && editing.source(cx) == Some(EditSource::Keyboard) {
                            editing.finish(window, cx);
                        }
                    })
                    .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                        more(window, cx);
                    })
                    .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                        less(window, cx);
                    })
            })
    }
}

/// How the pad looks on top of its grid and its trail.
struct Look {
    boundary: Hsla,
    handle: Hsla,
    accent: Hsla,
    /// Whether the handle is held.
    active: bool,
    /// Whether four corners frame the handle.
    grip: bool,
}

impl Look {
    fn draw(&self, pen: &mut Pen, side: f32, at: Pixel) {
        pen.outline(0.0, 0.0, side, side, self.boundary);
        let (x, y) = (at.x as f32, at.y as f32);
        if self.active {
            pen.rect(x - 4.0, y - 4.0, 8.0, 8.0, self.accent);
        }
        pen.rect(x - 2.0, y - 2.0, 4.0, 4.0, self.handle);
        if self.grip {
            pen.art(x - 6.0, y - 6.0, &art::GRIP, Turn::None, self.accent);
        }
    }
}

impl Regions for XYPad {
    type Reading = XYPadReading;

    fn shell(&mut self) -> &mut Shell<XYPadReading> {
        &mut self.shell
    }
}

impl RenderOnce for XYPad {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            plane,
            disabled,
            ..
        } = self;
        let controls = [(Axis::X, "x"), (Axis::Y, "y")].map(|(axis, name)| {
            let id = key(&id, name);
            (axis, Control::new(&id, disabled, window, cx), id)
        });
        let editing = Gesture::new(
            &id,
            self.value,
            self.on_change,
            self.on_commit,
            disabled,
            window,
            cx,
        );
        let value = expect("XYPad", plane.settle(editing.get(cx)));
        let side = expect("XYPad", pixels(self.size, 32.0));
        let pixel = expect("XYPad", project(value, plane.x, plane.y, side as i32));
        let handle = Handle {
            plane,
            shown: value,
            default: self
                .default_value
                .map(|value| expect("XYPad", plane.settle(value))),
            editing,
        };
        let active = handle.editing.is_active(cx);
        let reading = XYPadReading {
            label: self.label,
            value,
            x_range: plane.x,
            y_range: plane.y,
            x_label: self.x_label,
            y_label: self.y_label,
            active,
            disabled,
        };

        let sheet = drag_sheet(&id, !disabled, window, cx, {
            let handle = handle.clone();
            move |drag, window, cx| handle.drag(drag, f64::from(side), window, cx)
        });
        let focused = controls
            .iter()
            .any(|(_, control, _)| control.focus_visible(window));
        let hovered = controls.iter().any(|(_, control, _)| control.hovered()) && !focused;
        let sliders = controls.map(|(axis, control, id)| {
            on_blur(&id, &control.focus_handle(cx), window, cx, {
                let editing = handle.editing.clone();
                move |window, cx| editing.finish(window, cx)
            });
            let axis_label = match axis {
                Axis::X => &reading.x_label,
                Axis::Y => &reading.y_label,
            };
            let name = format!("{} {axis_label}", reading.label);
            handle.slider(axis, name, &control, disabled, cx)
        });

        let om = self.om;
        let labels = || {
            (
                Label::new(reading.x_label.clone()),
                Label::new(reading.y_label.clone()),
            )
        };
        let name_axes = |(x, y): (Label, Label)| {
            div()
                .flex()
                .gap(px(16.0))
                .child(x.tone_or(Tone::Blue).inside())
                .child(y.tone_or(Tone::Pink).inside())
        };
        let axis_labels = om
            .axis_labels
            .render_with(&reading, labels, name_axes, window, cx);
        let plot = |grid: Grid| grid.point(value).backdrop(plane.x, plane.y, side);
        let grid = om.grid.render_with(&reading, Grid::new, plot, window, cx);
        let follow = |trail: MovementTrail| {
            trail
                .points_or(false)
                .leading_to(value)
                .x_range(plane.x)
                .y_range(plane.y)
                .size(side)
        };
        let trail = om.trail.render(&reading, follow, window, cx);
        let numbers = |grid: Grid| {
            grid.point(value)
                .x_range(plane.x)
                .y_range(plane.y)
                .display(GridDisplay::Coordinates)
        };
        let coordinates = om
            .coordinates
            .render_with(&reading, Grid::new, numbers, window, cx);
        let binding = om.binding.render(&reading, |binding| binding, window, cx);

        let look = Look {
            boundary: if active || disabled {
                theme.line
            } else if focused {
                theme.blue
            } else if hovered {
                theme.muted
            } else {
                theme.line
            },
            handle: theme.paper,
            accent: theme.blue,
            active,
            grip: active || hovered,
        };
        let line = theme.line;
        let cross = drawing(side, side, move |pen, _| {
            let middle = (side / 2.0).round();
            pen.rect(1.0, middle, side - 2.0, 1.0, line);
            pen.rect(middle, 1.0, 1.0, side - 2.0, line);
        });
        let marks = drawing(side, side, move |pen, _| look.draw(pen, side, pixel));
        let layer = || div().absolute().inset_0();
        let pad = div()
            .relative()
            .flex_none()
            .size(px(side))
            .overflow_hidden()
            .when(hovered && !active, |pad| pad.bg(theme.panel))
            .when(disabled, |pad| pad.opacity(DISABLED_OPACITY))
            .child(cross)
            .children(grid.map(|grid| layer().child(grid)))
            .children(trail.map(|trail| layer().child(trail)))
            .child(marks.absolute().inset_0())
            .children(sliders)
            .child(sheet);
        let core = div()
            .id(id)
            .role(Role::Group)
            .aria_label(reading.label.clone())
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.0))
            .children(axis_labels)
            .child(pad)
            .children(coordinates)
            .children(binding);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLANE: Plane = Plane {
        x: AxisRange::new(-16.0, 16.0).step(0.5),
        y: AxisRange::new(-8.0, 8.0).step(0.25),
    };

    #[test]
    fn keys_move_one_axis_by_its_own_step() {
        let from = Point::new(12.0, 5.0);
        let press = |axis, key| PLANE.press(axis, key, from).map(Result::unwrap);
        assert_eq!(press(Axis::X, "left"), Some(Point::new(11.5, 5.0)));
        assert_eq!(press(Axis::Y, "up"), Some(Point::new(12.0, 5.25)));
        assert_eq!(press(Axis::Y, "home"), Some(Point::new(12.0, -8.0)));
        assert_eq!(press(Axis::X, "enter"), None);
    }

    #[test]
    fn settles_each_axis_on_its_own_step() {
        let settled = PLANE.settle(Point::new(3.3, 99.0));
        assert_eq!(settled, Ok(Point::new(3.5, 8.0)));
    }
}
