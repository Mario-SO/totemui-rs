use std::cell::Cell;
use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext};
use totemui::{Edit, EditSource, StepGrid, StepGridOm, StepTrack};

use crate::support::{Hands, Log, mount};

type Rows = Vec<String>;

/// Two empty rows of eight cells, 16 pixels apart, and no labels in front of them.
fn grid() -> StepGrid {
    let tracks = [
        StepTrack::new("kick", "KCK").name("KICK"),
        StepTrack::new("hat", "HAT"),
    ];
    StepGrid::new("pattern", "Pattern", tracks, vec![vec![false; 8]; 2])
        .om(StepGridOm::none().lamps(true).playhead(true))
        .step(Some(2))
}

fn rows_of(pattern: &[Vec<bool>]) -> Rows {
    let row = |row: &Vec<bool>| row.iter().map(|on| if *on { '#' } else { '.' }).collect();
    pattern.iter().map(row).collect()
}

/// A grid that writes its commits down, as text.
fn logged(log: Log<(Rows, EditSource)>) -> StepGrid {
    grid().on_commit(move |Edit { value, source }, _, _| log.push((rows_of(value), *source)))
}

fn lit(cx: &mut VisualTestContext, name: &str) -> bool {
    cx.aria(name)["toggled"] == "True"
}

fn cell(row: u16, column: u16) -> (f32, f32) {
    (f32::from(column) * 16.0 + 8.0, f32::from(row) * 16.0 + 8.0)
}

#[gpui::test]
fn a_stroke_paints_without_gaps_and_commits_once(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| logged(log.clone()));
    let ((x, y), (to, _)) = (cell(0, 1), cell(0, 5));
    cx.press(x, y);
    assert!(lit(cx, "KICK step 2"));
    cx.drag(to, y);
    cx.drag(900.0, y);
    assert!(commits.take().is_empty());
    cx.release(900.0, y);
    let painted = vec![".#######".to_string(), "........".to_string()];
    assert_eq!(commits.take(), [(painted, EditSource::Pointer)]);
    // A press on a lit cell clears.
    cx.press(x, y);
    cx.drag(x + 16.0, y);
    cx.release(x + 16.0, y);
    let cleared = vec!["...#####".to_string(), "........".to_string()];
    assert_eq!(commits.take(), [(cleared, EditSource::Pointer)]);
}

#[gpui::test]
fn escape_undoes_a_stroke(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| logged(log.clone()));
    let (x, y) = cell(1, 1);
    cx.press(x, y);
    cx.drag(x + 32.0, y);
    assert!(lit(cx, "HAT step 4"));
    cx.keys("escape");
    cx.drag(x + 64.0, y);
    cx.release(x + 64.0, y);
    assert!(!lit(cx, "HAT step 2"));
    assert!(!lit(cx, "HAT step 5"));
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn keys_move_between_cells_and_flip_them(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| logged(log.clone()));
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("KICK step 1"));
    cx.keys("right down left left");
    assert_eq!(cx.focused().as_deref(), Some("HAT step 1"));
    cx.keys("space");
    let flipped = vec!["........".to_string(), "#.......".to_string()];
    assert_eq!(commits.take(), [(flipped, EditSource::Keyboard)]);
    cx.keys("end enter");
    assert!(lit(cx, "HAT step 8"));
    assert_eq!(commits.take().len(), 1);
}

#[gpui::test]
fn becoming_disabled_undoes_a_stroke_at_once(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let cx = mount(cx, move |_, _| grid().disabled(prop.get()));
    let (x, y) = cell(0, 3);
    cx.press(x, y);
    assert!(lit(cx, "KICK step 4"));
    disabled.set(true);
    cx.update(|window, _| window.refresh());
    assert!(!lit(cx, "KICK step 4"));
    cx.release(x, y);
    cx.click(x, y);
    assert!(!lit(cx, "KICK step 4"));
}

/// An empty pattern of the shape the test sets, eight steps of two tracks at first.
fn shaped(
    cx: &mut TestAppContext,
    log: Log<(Rows, EditSource)>,
) -> (&mut VisualTestContext, Rc<Cell<(usize, usize)>>) {
    let shape = Rc::new(Cell::new((2, 8)));
    let prop = shape.clone();
    let cx = mount(cx, move |_, _| {
        let (rows, columns) = prop.get();
        let tracks = [("KICK", 1), ("HAT", 2)];
        let tracks = tracks
            .into_iter()
            .take(rows)
            .map(|(name, id)| StepTrack::new(id.to_string(), name));
        let log = log.clone();
        StepGrid::new(
            "pattern",
            "Pattern",
            tracks,
            vec![vec![false; columns]; rows],
        )
        .om(StepGridOm::none())
        .on_commit(move |Edit { value, source }, _, _| log.push((rows_of(value), *source)))
    });
    (cx, shape)
}

fn reshape(cx: &mut VisualTestContext, shape: &Cell<(usize, usize)>, next: (usize, usize)) {
    shape.set(next);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

#[gpui::test]
fn a_pattern_of_another_shape_drops_the_stroke(cx: &mut TestAppContext) {
    let commits = Log::new();
    let (cx, shape) = shaped(cx, commits.clone());
    for (row, next) in [(0, (2, 4)), (1, (1, 8)), (0, (0, 0)), (0, (2, 0))] {
        reshape(cx, &shape, (2, 8));
        let (x, y) = cell(row, 6);
        cx.press(x, y);
        reshape(cx, &shape, next);
        // The button is still down, but it paints no more.
        let (x, y) = cell(0, 1);
        cx.drag(x, y);
        cx.release(x, y);
        assert!(commits.take().is_empty());
        reshape(cx, &shape, (2, 8));
        assert!(!lit(cx, "KICK step 2"));
    }
    // The next press starts afresh.
    let (x, y) = cell(0, 1);
    cx.click(x, y);
    assert!(lit(cx, "KICK step 2"));
    assert_eq!(commits.take().len(), 1);
}

#[gpui::test]
fn escape_does_not_bring_back_another_shape(cx: &mut TestAppContext) {
    let commits = Log::new();
    let (cx, shape) = shaped(cx, commits.clone());
    let (x, y) = cell(0, 2);
    cx.press(x, y);
    reshape(cx, &shape, (2, 4));
    cx.keys("escape");
    cx.release(x, y);
    assert!(!lit(cx, "KICK step 3"));
    assert!(commits.take().is_empty());
    let (x, y) = cell(1, 0);
    cx.click(x, y);
    let pressed = vec!["....".to_string(), "#...".to_string()];
    assert_eq!(commits.take(), [(pressed, EditSource::Pointer)]);
}

#[gpui::test]
fn keys_start_inside_a_grid_that_shrank(cx: &mut TestAppContext) {
    let (cx, shape) = shaped(cx, Log::new());
    let (x, y) = cell(0, 6);
    cx.click(x, y);
    reshape(cx, &shape, (2, 4));
    cx.keys("tab left");
    assert_eq!(cx.focused().as_deref(), Some("KICK step 3"));
}

#[gpui::test]
fn a_pattern_of_the_same_shape_keeps_the_stroke(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let lit_row = Rc::new(Cell::new(false));
    let prop = lit_row.clone();
    let cx = mount(cx, move |_, _| {
        let log = log.clone();
        let tracks = [StepTrack::new("a", "A"), StepTrack::new("b", "B")];
        StepGrid::new(
            "grid",
            "Grid",
            tracks,
            vec![vec![false; 4], vec![prop.get(); 4]],
        )
        .om(StepGridOm::none())
        .on_commit(move |Edit { value, source }, _, _| log.push((rows_of(value), *source)))
    });
    let ((x, y), (to, _)) = (cell(0, 0), cell(0, 2));
    cx.press(x, y);
    lit_row.set(true);
    cx.update(|window, _| window.refresh());
    cx.drag(to, y);
    cx.release(to, y);
    let painted = vec!["###.".to_string(), "####".to_string()];
    assert_eq!(commits.take(), [(painted, EditSource::Pointer)]);
}

#[gpui::test]
fn keys_follow_a_track_to_its_new_place(cx: &mut TestAppContext) {
    let turned = Rc::new(Cell::new(false));
    let prop = turned.clone();
    let cx = mount(cx, move |_, _| {
        let mut tracks = ["A", "B", "C"].map(|name| StepTrack::new(name, name));
        if prop.get() {
            tracks.reverse();
        }
        StepGrid::new("grid", "Grid", tracks, vec![vec![false; 4]; 3]).om(StepGridOm::none())
    });
    let (x, y) = cell(0, 1);
    cx.click(x, y);
    assert_eq!(cx.focused().as_deref(), Some("A step 2"));
    turned.set(true);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.keys("up");
    assert_eq!(cx.focused().as_deref(), Some("B step 2"));
}

#[gpui::test]
fn an_empty_grid_draws(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| StepGrid::new("none", "None", [], vec![]));
    cx.click(1.0, 1.0);
    assert_eq!(cx.aria("None")["role"], "Group");
}

#[gpui::test]
#[should_panic(expected = "StepGrid")]
fn names_itself_when_its_rows_are_uneven(cx: &mut TestAppContext) {
    let tracks = [StepTrack::new("a", "A"), StepTrack::new("b", "B")];
    let tracks = std::cell::RefCell::new(Some(tracks));
    mount(cx, move |_, _| {
        let tracks = tracks.take().into_iter().flatten();
        StepGrid::new("grid", "Grid", tracks, vec![vec![true], vec![]])
    });
}
