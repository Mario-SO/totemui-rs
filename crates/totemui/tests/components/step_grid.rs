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

fn rows(pattern: &[Vec<bool>]) -> Rows {
    let row = |row: &Vec<bool>| row.iter().map(|on| if *on { '#' } else { '.' }).collect();
    pattern.iter().map(row).collect()
}

/// A grid that writes its commits down, as text.
fn logged(log: Log<(Rows, EditSource)>) -> StepGrid {
    grid().on_commit(move |Edit { value, source }, _, _| log.push((rows(value), *source)))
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
