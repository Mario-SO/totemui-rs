//! The components that share a plane: a pad, and the readouts around it.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};
use totemui::{
    AxisRange, Binding, Edit, EditSource, Grid, GridDisplay, GridDistance, GridOm, GridQuadrants,
    GridSystem, Label, MovementTrail, MovementTrailOm, Part, Point, Supplied, XYPad, XYPadOm,
    prelude::*,
};

use crate::support::{Hands, Log, at, mount};

const X: AxisRange = AxisRange::new(-16.0, 16.0).step(0.5);
const Y: AxisRange = AxisRange::new(-8.0, 8.0).step(0.25);

fn pad() -> XYPad {
    XYPad::new("pad", "Move", (12.0, 5.0)).x_range(X).y_range(Y)
}

fn value(cx: &mut VisualTestContext) -> (f64, f64) {
    let mut axis = |name| cx.aria(name)["numeric_value"].as_f64().unwrap();
    (axis("Move X"), axis("Move Y"))
}

fn edit(x: f64, y: f64, source: EditSource) -> Edit<Point> {
    Edit {
        value: Point::new(x, y),
        source,
    }
}

#[gpui::test]
fn a_pad_has_a_slider_for_each_axis(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| pad().y_label("TILT"));
    assert_eq!(cx.aria("Move")["role"], "Group");
    let (x, y) = (cx.aria("Move X"), cx.aria("Move TILT"));
    assert_eq!(x["role"], "Slider");
    assert_eq!(x["orientation"], "Horizontal");
    assert_eq!(x["max_numeric_value"], 16.0);
    assert_eq!(y["orientation"], "Vertical");
    assert_eq!(y["min_numeric_value"], -8.0);
    assert_eq!(y["numeric_value_step"], 0.25);
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("Move X"));
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("Move TILT"));
}

#[gpui::test]
fn keys_move_an_axis_and_commit_on_release(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| pad().on_commit(log.listener()));
    cx.keys("tab");
    cx.simulate_keystrokes("left left");
    assert_eq!(value(cx), (11.0, 5.0));
    assert!(commits.take().is_empty());
    // Leaving the axis lets go of it too.
    cx.keys("tab up");
    assert_eq!(value(cx), (11.0, 5.25));
    let keyboard = EditSource::Keyboard;
    let expected = [edit(11.0, 5.0, keyboard), edit(11.0, 5.25, keyboard)];
    assert_eq!(commits.take(), expected);
    cx.simulate_keystrokes("end");
    assert_eq!(value(cx), (11.0, 8.0));
    cx.keys("escape end");
    assert_eq!(value(cx), (11.0, 5.25));
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn a_drag_moves_both_axes_and_commits_once(cx: &mut TestAppContext) {
    let (changes, commits) = (Log::new(), Log::new());
    let (changed, committed) = (changes.clone(), commits.clone());
    let held = Rc::new(Cell::new(Point::new(12.0, 5.0)));
    let active = Rc::new(Cell::new(false));
    let seen = active.clone();
    let cx = mount(cx, move |_, _| {
        let (held, changed, seen) = (held.clone(), changed.clone(), seen.clone());
        XYPad::new("pad", "Move", held.get())
            .x_range(X)
            .y_range(Y)
            .on_change(move |point, _, _| {
                held.set(*point);
                changed.push(*point);
            })
            .on_commit(committed.listener())
            .trailing(move |reading, _, _| {
                seen.set(reading.active);
                Label::new("")
            })
    });
    cx.press(64.0, 64.0);
    assert_eq!(value(cx), (0.0, 0.0));
    assert!(active.get());
    assert_eq!(cx.focused().as_deref(), Some("Move Y"));
    // Past the upper right corner.
    cx.drag(154.0, -12.0);
    assert!(commits.take().is_empty());
    cx.release(154.0, -12.0);
    assert!(!active.get());
    assert_eq!(
        changes.take(),
        [Point::new(0.0, 0.0), Point::new(16.0, 8.0)]
    );
    assert_eq!(commits.take(), [edit(16.0, 8.0, EditSource::Pointer)]);
}

#[gpui::test]
fn escape_puts_the_handle_back(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| pad().on_commit(log.listener()));
    cx.press(0.0, 127.0);
    cx.drag(-10.0, 142.0);
    assert_eq!(value(cx), (-16.0, -8.0));
    cx.keys("escape");
    cx.drag(64.0, 64.0);
    cx.release(64.0, 64.0);
    assert_eq!(value(cx), (12.0, 5.0));
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn shift_moves_the_handle_finely(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| pad());
    let shift = Modifiers::shift();
    cx.simulate_mouse_down(at(20.0, 20.0), MouseButton::Left, shift);
    assert_eq!(value(cx), (12.0, 5.0));
    // Forty pixels are ten units across and five up. A tenth of that is one and a half.
    cx.simulate_mouse_move(at(60.0, 60.0), MouseButton::Left, shift);
    assert_eq!(value(cx), (13.0, 4.5));
}

#[gpui::test]
fn a_double_click_or_delete_restores_the_default(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| pad().default_value((1.0, 2.0)));
    cx.double_click(20.0, 20.0);
    assert_eq!(value(cx), (1.0, 2.0));
    cx.click(64.0, 64.0);
    assert_eq!(value(cx), (0.0, 0.0));
    cx.keys("delete");
    assert_eq!(value(cx), (1.0, 2.0));
}

#[gpui::test]
fn a_disabled_pad_ignores_input(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let cx = mount(cx, move |_, _| {
        pad().disabled(prop.get()).on_commit(log.listener())
    });
    cx.press(64.0, 64.0);
    disabled.set(true);
    cx.update(|window, _| window.refresh());
    assert_eq!(value(cx), (12.0, 5.0));
    cx.release(64.0, 64.0);
    assert_eq!(value(cx), (12.0, 5.0));
    cx.click(16.0, 16.0);
    cx.keys("tab left");
    assert_eq!(value(cx), (12.0, 5.0));
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn a_pad_hands_its_value_to_its_parts(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let trail = MovementTrail::new([Point::new(0.0, 5.0)]).id("trail");
        let om = XYPadOm::new()
            .axis_labels(Part::with(|(x, y): (Label, Label)| (x.id("x"), y.id("y"))))
            .grid(true)
            .coordinates(Part::with(|grid: Grid| grid.id("coordinates")))
            .trail(trail)
            .binding(Binding::midi("CC 07"));
        pad().x_label("PAN").y_label("TILT").om(om)
    });
    cx.aria("PAN");
    cx.aria("TILT");
    cx.aria("X 12, Y 05");
    cx.aria("Movement trail, 2 samples, latest X 12, Y 5");
}

#[gpui::test]
fn a_pad_takes_parts_of_your_own(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let own = Supplied::custom(|reading: &totemui::XYPadReading, _, _| {
            Label::new(format!("AT {}", reading.value.x)).id("own")
        });
        pad().om(XYPadOm::new().binding(own))
    });
    cx.aria("AT 12");
}

#[gpui::test]
#[should_panic(expected = "XYPad")]
fn a_pad_names_itself_when_a_range_is_empty(cx: &mut TestAppContext) {
    mount(cx, |_, _| pad().x_range(AxisRange::new(4.0, 4.0)));
}

#[gpui::test]
fn a_grid_reads_its_coordinates(cx: &mut TestAppContext) {
    let grid = |system| {
        Grid::new()
            .system(system)
            .display(GridDisplay::Coordinates)
            .point((12.0, 5.0))
            .id("grid")
    };
    let at = mount(cx, move |_, _| grid(GridSystem::Cartesian));
    at.aria("X 12, Y 05");
    let at = mount(cx, move |_, _| grid(GridSystem::Polar));
    at.aria("R 13, A 22.62");
}

#[gpui::test]
fn a_grid_describes_its_marks(cx: &mut TestAppContext) {
    let readings = Rc::new(Cell::new((None, None, None)));
    let seen = readings.clone();
    let cx = mount(cx, move |_, _| {
        let seen = seen.clone();
        let om = GridOm::new()
            .point(true)
            .previous(true)
            .trail(true)
            .system(true)
            .quadrants(Part::with(|names: GridQuadrants| names.upper_right("NE")))
            .distance(GridDistance::Travel);
        Grid::new()
            .system(GridSystem::Polar)
            .x_range(X)
            .y_range(Y)
            .point((12.0, 5.0))
            .previous((0.0, 5.0))
            .om(om)
            .trailing(move |reading, _, _| {
                seen.set((reading.radius, reading.angle, reading.travel));
                Label::new("")
            })
            .id("grid")
    });
    let grid = "polar grid, X 12, Y 5, previous X 0, Y 5, 2 trail samples";
    assert_eq!(cx.aria(grid)["role"], "Image");
    let (radius, angle, travel) = readings.get();
    assert_eq!((radius, travel), (Some(13.0), Some(12.0)));
    assert!((angle.unwrap() - 22.62).abs() < 0.01);
}

#[gpui::test]
fn a_trail_says_where_it_ends(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let points = [(0.0, 5.0), (12.0, 5.0)].map(Point::from);
        MovementTrail::new(points)
            .om(MovementTrailOm::new().grid(true))
            .id("trail")
    });
    let trail = cx.aria("Movement trail, 2 samples, latest X 12, Y 5");
    assert_eq!(trail["role"], "Image");
}

#[gpui::test]
fn a_trail_can_be_empty_or_short(cx: &mut TestAppContext) {
    mount(cx, |_, _| MovementTrail::new([]));
    mount(cx, |_, _| MovementTrail::new([Point::new(0.0, 0.0)]));
}
