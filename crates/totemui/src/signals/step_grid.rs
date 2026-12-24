use std::rc::Rc;

use gpui::{
    AccessibleAction, App, ClickEvent, ElementId, FocusHandle, Hsla, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, RenderOnce, Rgba, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, DISABLED_OPACITY, claim_activation, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::gesture::Editing;
use crate::internal::pixels::{Pen, drawing};
use crate::internal::pointer::{Drag, Phase, drag_sheet};
use crate::internal::range::{expect, pixels, require};
use crate::internal::state::{Handler, key};
use crate::readouts::{Label, StateLamp, StateLampOm};
use crate::theme::Theme;
use crate::types::{Edit, EditSource, Tone};

/// One row of a [`StepGrid`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepTrack {
    /// What sets it apart. Unique in the grid.
    pub id: SharedString,
    /// The text in front of it.
    pub label: SharedString,
    /// What to call it aloud, when the label is an abbreviation.
    pub name: Option<SharedString>,
    /// The color of its lit steps.
    pub tone: Tone,
}

impl StepTrack {
    /// A row whose lit steps are paper.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            name: None,
            tone: Tone::Paper,
        }
    }

    /// What to call it aloud, when the label is an abbreviation.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The color of its lit steps.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// Which steps are lit: one row for each track, and one column for each step.
pub type StepPattern = Vec<Vec<bool>>;

/// What a [`StepGrid`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepGridReading {
    /// The rows.
    pub tracks: Vec<StepTrack>,
    /// Which steps are lit.
    pub value: StepPattern,
    /// The step now playing.
    pub step: Option<usize>,
    /// Whether a stroke is painting.
    pub active: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`StepGrid`]. It has labels unless told otherwise.
#[derive(Clone, Copy, Debug)]
pub struct StepGridOm {
    labels: bool,
    lamps: bool,
    playhead: bool,
}

impl Default for StepGridOm {
    fn default() -> Self {
        Self {
            labels: true,
            lamps: false,
            playhead: false,
        }
    }
}

impl StepGridOm {
    /// The labels and nothing else.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().labels(false)
    }

    /// Name each row.
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = labels;
        self
    }

    /// Put a lamp below each step, lit while that step plays.
    pub fn lamps(mut self, lamps: bool) -> Self {
        self.lamps = lamps;
        self
    }

    /// Draw a line through the step now playing.
    pub fn playhead(mut self, playhead: bool) -> Self {
        self.playhead = playhead;
        self
    }
}

/// A pattern of steps for a few tracks.
///
/// A press flips a step, and a drag paints what that press began. The arrow keys, Home and End
/// move between steps, and Enter or Space flips one. Escape undoes a stroke while the button is
/// down.
///
/// ```
/// use totemui::{StepGrid, StepGridOm, StepTrack, Tone};
///
/// let tracks = [
///     StepTrack::new("kick", "KCK").name("KICK").tone(Tone::Red),
///     StepTrack::new("hat", "HAT").tone(Tone::Blue),
/// ];
/// let pattern = vec![vec![true, false, false, false], vec![true; 4]];
/// let grid = StepGrid::new("pattern", "Pattern", tracks, pattern)
///     .step(Some(2))
///     .om(StepGridOm::new().lamps(true));
/// ```
///
/// # Panics
///
/// If there is not one row for each track, if the rows differ in length, or if the cell size is
/// not finite.
#[derive(IntoElement)]
pub struct StepGrid {
    id: ElementId,
    label: SharedString,
    tracks: Vec<StepTrack>,
    value: StepPattern,
    step: Option<usize>,
    group: usize,
    cell: f32,
    disabled: bool,
    on_change: Option<Handler<StepPattern>>,
    on_commit: Option<Handler<Edit<StepPattern>>>,
    om: StepGridOm,
    shell: Shell<StepGridReading>,
}

impl StepGrid {
    /// A grid with a row of `value` for each of `tracks`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        tracks: impl IntoIterator<Item = StepTrack>,
        value: impl Into<StepPattern>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tracks: tracks.into_iter().collect(),
            value: value.into(),
            step: None,
            group: 4,
            cell: 16.0,
            disabled: false,
            on_change: None,
            on_commit: None,
            om: StepGridOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the pattern: run this with each new one, and pass it back in `value`.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&StepPattern, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this once for each press or stroke that changed the pattern.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<StepPattern>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// The step now playing, counted from zero.
    pub fn step(mut self, step: Option<usize>) -> Self {
        self.step = step;
        self
    }

    /// How many steps make a beat. The first of each is brighter. The default is 4.
    pub fn group(mut self, group: usize) -> Self {
        self.group = group;
        self
    }

    /// The side of a cell in pixels, with the gap after it. The default is 16.
    pub fn cell(mut self, cell: f32) -> Self {
        self.cell = cell;
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: StepGridOm) -> Self {
        self.om = om;
        self
    }
}

/// A step on a track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Place {
    row: usize,
    column: usize,
}

/// What a stroke paints, and where it was last.
#[derive(Clone, Copy)]
struct Stroke {
    on: bool,
    last: Place,
}

/// A grid of steps that has at least one.
#[derive(Clone, Copy)]
struct Board {
    rows: usize,
    columns: usize,
}

impl Board {
    /// The cell under a point, or the nearest one.
    fn at(self, x: f64, y: f64, side: f32) -> Place {
        let index =
            |at: f64, count: usize| ((at / f64::from(side)).max(0.0) as usize).min(count - 1);
        Place {
            row: index(y, self.rows),
            column: index(x, self.columns),
        }
    }

    /// The nearest cell to one that may be gone since the pattern shrank.
    fn clamp(self, Place { row, column }: Place) -> Place {
        Place {
            row: row.min(self.rows.saturating_sub(1)),
            column: column.min(self.columns.saturating_sub(1)),
        }
    }

    /// Where a key goes from `place`, if it is one that moves.
    fn press(self, key: &str, Place { row, column }: Place) -> Option<Place> {
        let (last_row, last_column) = (self.rows - 1, self.columns - 1);
        let (row, column) = match key {
            "left" => (row, column.saturating_sub(1)),
            "right" => (row, (column + 1).min(last_column)),
            "up" => (row.saturating_sub(1), column),
            "down" => ((row + 1).min(last_row), column),
            "home" => (row, 0),
            "end" => (row, last_column),
            _ => return None,
        };
        Some(Place { row, column })
    }
}

/// Light or clear every cell on the way. A fast drag skips cells between events.
fn paint(pattern: &StepPattern, from: Place, to: Place, on: bool) -> StepPattern {
    let mut next = pattern.clone();
    let count = from
        .row
        .abs_diff(to.row)
        .max(from.column.abs_diff(to.column))
        .max(1);
    let between = |from: usize, to: usize, index: usize| {
        let (from, to) = (from as f64, to as f64);
        (from + (to - from) * index as f64 / count as f64).round() as usize
    };
    for index in 0..=count {
        let row = between(from.row, to.row, index);
        next[row][between(from.column, to.column, index)] = on;
    }
    next
}

/// The colors of a cell.
#[derive(Clone, Copy)]
struct Look {
    fill: Option<Hsla>,
    border: Hsla,
    /// The keyboard put focus here.
    ring: Option<(Hsla, Hsla)>,
}

impl Look {
    fn draw(self, pen: &mut Pen, side: f32) {
        if let Some(fill) = self.fill {
            pen.rect(0.0, 0.0, side, side, fill);
        }
        pen.outline(0.0, 0.0, side, side, self.border);
        if let Some((ring, clear)) = self.ring {
            // Ink inside the ring keeps it clear of a lit cell.
            pen.outline(1.0, 1.0, side - 2.0, side - 2.0, clear);
            pen.outline(-1.0, -1.0, side + 2.0, side + 2.0, ring);
        }
    }

    /// The color of a pixel in the middle column, `y` pixels from the top.
    fn middle(self, y: f32, side: f32) -> Option<Hsla> {
        if y == 0.0 || y == side - 1.0 {
            return Some(self.border);
        }
        match self.ring {
            Some((_, clear)) if y == 1.0 || y == side - 2.0 => Some(clear),
            _ => self.fill,
        }
    }
}

/// What a line in `color` turns into over `beneath`, where it is blended by difference.
fn difference(color: Hsla, beneath: Hsla) -> Hsla {
    let (color, beneath) = (Rgba::from(color), Rgba::from(beneath));
    Rgba {
        r: (color.r - beneath.r).abs(),
        g: (color.g - beneath.g).abs(),
        b: (color.b - beneath.b).abs(),
        a: 1.0,
    }
    .into()
}

impl Regions for StepGrid {
    type Reading = StepGridReading;

    fn shell(&mut self) -> &mut Shell<StepGridReading> {
        &mut self.shell
    }
}

impl RenderOnce for StepGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            tracks,
            step,
            disabled,
            om,
            ..
        } = self;
        let columns = self.value.first().map_or_default(Vec::len);
        let even = self.value.iter().all(|row| row.len() == columns);
        require(
            "StepGrid",
            self.value.len() == tracks.len() && even,
            "Expected one row per track, all the same length",
        );
        let side = expect("StepGrid", pixels(self.cell, 8.0));
        let editing = Editing::<StepPattern, Stroke>::new(
            &id,
            self.value,
            self.on_change,
            self.on_commit,
            disabled,
            window,
            cx,
        );
        // A stroke has no place in a pattern of another shape.
        let shape = |pattern: &StepPattern| (pattern.len(), pattern.first().map(Vec::len));
        if let Some(session) = editing.session(cx)
            && shape(&session.start) != shape(&editing.get(cx))
        {
            editing.forget(cx);
        }
        let active = editing.is_active(cx);
        let reading = StepGridReading {
            tracks,
            value: editing.get(cx),
            step,
            active,
            disabled,
        };
        let (tracks, pattern) = (&reading.tracks, &reading.value);
        let board = Board {
            rows: tracks.len(),
            columns,
        };
        let is_empty = board.rows == 0 || columns == 0;

        // Tab stops once: at the cell that had focus last.
        let home = window.use_keyed_state(key(&id, "home"), cx, |_, _| Place::default());
        let mut handles: Vec<FocusHandle> = Vec::new();
        let mut cells: Vec<(Place, ElementId, Control)> = Vec::new();
        for (row, track) in tracks.iter().enumerate() {
            for column in 0..columns {
                let place = Place { row, column };
                let track = ElementId::from((key(&id, "track"), track.id.clone()));
                let id = ElementId::from((track, SharedString::from(column.to_string())));
                let control = Control::new(&id, disabled, window, cx);
                handles.push(control.focus_handle(cx));
                cells.push((place, id, control));
            }
        }
        // Focus stays with its track when the tracks change places, and home goes along.
        let focused = handles.iter().position(|cell| cell.is_focused(window));
        let stop = focused.map_or_else(|| board.clamp(*home.read(cx)), |index| cells[index].0);
        home.update(cx, |home, _| *home = stop);
        for (place, _, control) in &cells {
            control.tab_stop(*place == stop, cx);
        }
        let visit = {
            let home = home.clone();
            move |place: Place, window: &mut Window, cx: &mut App| {
                home.update(cx, |home, cx| {
                    *home = place;
                    cx.notify();
                });
                if let Some(focus) = handles.get(place.row * columns + place.column) {
                    window.focus(focus, cx);
                }
            }
        };
        let visit = Rc::new(visit);

        let sheet = drag_sheet(&id, !disabled && !is_empty, window, cx, {
            let (editing, visit) = (editing.clone(), visit.clone());
            move |drag: &Drag, window: &mut Window, cx: &mut App| {
                // The last step can go while the button is down.
                if is_empty {
                    return;
                }
                let at = board.at(drag.x, drag.y, side);
                match drag.phase {
                    Phase::Start => {
                        // Focus goes to the cell that is home from now on.
                        window.prevent_default();
                        visit(at, window, cx);
                        let now = editing.get(cx);
                        let on = !now[at.row][at.column];
                        let stroke = Stroke { on, last: at };
                        editing.begin(EditSource::Pointer, Some(stroke), window, cx);
                        editing.set(paint(&now, at, at, on), window, cx);
                    }
                    Phase::Move => {
                        let Some(stroke) = editing.session(cx).and_then(|session| session.drag)
                        else {
                            return;
                        };
                        if at != stroke.last {
                            let next = paint(&editing.get(cx), stroke.last, at, stroke.on);
                            editing.set(next, window, cx);
                            editing.set_drag(Stroke { last: at, ..stroke }, cx);
                        }
                    }
                    Phase::End => editing.finish(window, cx),
                    Phase::Lost => editing.cancel(window, cx),
                }
            }
        });
        let on_key_down = {
            let (editing, visit) = (editing.clone(), visit.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let key = event.keystroke.key.as_str();
                if key == "escape" && editing.source(cx).is_some() {
                    editing.cancel(window, cx);
                } else if let Some(next) = board.press(key, *home.read(cx))
                    && is_plain(event)
                {
                    visit(next, window, cx);
                } else {
                    return;
                }
                cx.stop_propagation();
            }
        };

        let size = side - 1.0;
        let looks: Vec<Look> = cells
            .iter()
            .map(|(place, _, control)| {
                let now = step == Some(place.column);
                let hovered = control.hovered() && !active;
                let lit = pattern[place.row][place.column];
                let tone = theme.tone(tracks[place.row].tone);
                let beat = place.column.is_multiple_of(self.group);
                Look {
                    fill: match (lit, now, hovered) {
                        (true, true, _) => Some(theme.pink),
                        (_, _, true) => Some(theme.panel),
                        (true, ..) => Some(tone),
                        _ => None,
                    },
                    border: match (hovered, now) {
                        (true, _) => theme.paper,
                        (_, true) => theme.pink,
                        _ if lit => tone,
                        _ if beat => theme.muted,
                        _ => theme.line,
                    },
                    ring: control
                        .focus_visible(window)
                        .then_some((theme.blue, theme.ink)),
                }
            })
            .collect();
        let playing = step.filter(|step| *step < columns);
        let depth = board.rows as f32 * side + if om.lamps { LAMPS } else { 0.0 };
        let playhead = playing.filter(|_| om.playhead).map(|step| {
            let line: Vec<Look> = looks.iter().skip(step).step_by(columns).copied().collect();
            let (paper, ink) = (theme.paper, theme.ink);
            drawing(1.0, depth, move |pen, _| {
                for y in 0..depth as usize {
                    let y = y as f32;
                    let row = (y / side).floor();
                    let look = line.get(row as usize);
                    let beneath = look
                        .filter(|_| y - row * side < size)
                        .and_then(|look| look.middle(y - row * side, size));
                    pen.rect(0.0, y, 1.0, 1.0, difference(paper, beneath.unwrap_or(ink)));
                }
            })
            .absolute()
            .top_0()
            .left(px(step as f32 * side + ((side - 1.0) / 2.0).floor()))
        });

        let mut rows: Vec<_> = tracks.iter().map(|_| div().flex().h(px(side))).collect();
        for ((place, id, control), look) in cells.into_iter().zip(looks) {
            let track = &tracks[place.row];
            let name = track.name.as_ref().unwrap_or(&track.label);
            let face = div().relative().flex_none().size(px(size)).mr(px(1.0));
            let face = face.child(drawing(size, size, move |pen, _| look.draw(pen, size)));
            let button = if disabled {
                // The whole board is dimmed at once.
                face.id(id)
            } else {
                control.attach(face, cx)
            };
            let button = button
                .role(Role::Button)
                .aria_label(format!("{name} step {}", place.column + 1))
                .aria_toggled(pattern[place.row][place.column].into())
                .when(!disabled, |button| {
                    // The pointer paints on press. This is for the keyboard and assistive
                    // technology.
                    let toggle = {
                        let (editing, visit) = (editing.clone(), visit.clone());
                        Rc::new(move |window: &mut Window, cx: &mut App| {
                            if editing.source(cx).is_some() {
                                return;
                            }
                            let now = editing.get(cx);
                            let next = paint(&now, place, place, !now[place.row][place.column]);
                            visit(place, window, cx);
                            editing.apply(next, EditSource::Keyboard, window, cx);
                        })
                    };
                    let press = toggle.clone();
                    button
                        .on_key_down(claim_activation)
                        .on_click(move |event, window, cx| {
                            if matches!(event, ClickEvent::Keyboard(_)) {
                                press(window, cx);
                            }
                        })
                        .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                            toggle(window, cx);
                        })
                });
            if let Some(line) = rows.get_mut(place.row) {
                line.extend([button.into_any_element()]);
            }
        }

        let labels = om.labels.then(|| {
            let width = Label::widest(tracks.iter().map(|track| &track.label), &theme, window);
            div()
                .flex_none()
                .w(px(width))
                .children(tracks.iter().map(|track| {
                    div()
                        .flex()
                        .items_center()
                        .h(px(side))
                        .child(Label::new(track.label.clone()).tone(Tone::Muted))
                }))
        });
        let lamps = om.lamps.then(|| {
            div()
                .relative()
                .h(px(LAMPS))
                .children((0..columns).map(|column| {
                    let left = column as f32 * side + ((side - 11.0) / 2.0).floor();
                    div()
                        .absolute()
                        .top(px(1.0))
                        .left(px(left))
                        .child(StateLamp::new(step == Some(column)).om(StateLampOm::none()))
                }))
        });
        let plot = div()
            .relative()
            .flex_none()
            .w(px(columns as f32 * side))
            .child(
                div()
                    .relative()
                    .children(rows)
                    .child(sheet)
                    .when(!is_empty, |cells| cells.on_key_down(on_key_down)),
            )
            .children(playhead)
            .children(lamps);
        let core = div()
            .id(id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .gap(px(6.0))
            .max_w_full()
            .when(disabled, |board| board.opacity(DISABLED_OPACITY))
            .children(labels)
            .child(plot);
        self.shell.wrap(&reading, core, window, cx)
    }
}

/// The room for the lamps below the cells.
const LAMPS: f32 = 13.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn place(row: usize, column: usize) -> Place {
        Place { row, column }
    }

    #[test]
    fn paints_the_cells_a_fast_drag_skipped() {
        let blank = vec![vec![false; 5]; 3];
        let painted = paint(&blank, place(0, 0), place(2, 4), true);
        let rows = painted
            .iter()
            .map(|row| row.iter().map(|on| if *on { '#' } else { '.' }).collect());
        assert_eq!(rows.collect::<Vec<String>>(), ["#....", ".##..", "...##"]);
    }

    #[test]
    fn keys_stop_at_the_edges() {
        let board = Board {
            rows: 2,
            columns: 8,
        };
        let press = |key| board.press(key, place(0, 7));
        assert_eq!(press("right"), Some(place(0, 7)));
        assert_eq!(press("up"), Some(place(0, 7)));
        assert_eq!(press("down"), Some(place(1, 7)));
        assert_eq!(press("home"), Some(place(0, 0)));
        assert_eq!(press("enter"), None);
    }

    #[test]
    fn a_point_outside_belongs_to_the_nearest_cell() {
        let board = Board {
            rows: 2,
            columns: 8,
        };
        assert_eq!(board.at(-4.0, 900.0, 16.0), place(1, 0));
        assert_eq!(board.at(31.9, 16.0, 16.0), place(1, 1));
    }
}
