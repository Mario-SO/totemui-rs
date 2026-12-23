use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window, div, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, Ringed, claim_activation, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::pixels::drawing;
use crate::internal::state::{Bindable, Handler, key};
use crate::internal::text::Text;
use crate::theme::Theme;
use crate::types::Tone;

/// One row of a [`Tree`], and the rows under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode {
    /// What the tree reports when this is picked. Unique within a tree.
    pub id: SharedString,
    /// The text on the row.
    pub label: SharedString,
    /// The rows under it. Even an empty list makes this a branch.
    pub children: Option<Vec<Self>>,
    /// The color of the text.
    pub tone: Option<Tone>,
    /// A short reading at the end of the row.
    pub note: Option<SharedString>,
}

impl TreeNode {
    /// A row that says `label`, with nothing under it.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: None,
            tone: None,
            note: None,
        }
    }

    /// Put rows under this one. Even an empty list makes it a branch.
    pub fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children = Some(children.into_iter().collect());
        self
    }

    /// The color of the text.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Put a word or a number at the end of the row.
    pub fn note(mut self, note: impl ToString) -> Self {
        self.note = Some(note.to_string().into());
        self
    }
}

/// What a [`Tree`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeReading {
    /// The outermost rows.
    pub nodes: Rc<[TreeNode]>,
    /// The id of the picked row.
    pub selected: Option<SharedString>,
    /// The ids of the open branches.
    pub expanded: Vec<SharedString>,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`Tree`]. All are on by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeOm {
    guides: bool,
    notes: bool,
}

impl Default for TreeOm {
    fn default() -> Self {
        Self::new()
    }
}

impl TreeOm {
    /// Every part.
    pub fn new() -> Self {
        Self {
            guides: true,
            notes: true,
        }
    }

    /// No parts.
    pub fn none() -> Self {
        Self {
            guides: false,
            notes: false,
        }
    }

    /// Draw a line down from each open branch.
    pub fn guides(mut self, guides: bool) -> Self {
        self.guides = guides;
        self
    }

    /// Show the notes at the end of the rows.
    pub fn notes(mut self, notes: bool) -> Self {
        self.notes = notes;
        self
    }
}

/// Rows inside rows, with branches that open and close.
///
/// A click or Enter picks a row, and opens or closes a branch. Up, Down, Home and End move along
/// the rows, Right and Left into and out of a branch, and a letter to the next row that starts
/// with it.
///
/// ```
/// use totemui::{Tone, Tree, TreeNode};
///
/// let tracks = Tree::new("tracks", "Tracks", [
///     TreeNode::new("drums", "DRUMS").note(2).children([
///         TreeNode::new("kick", "KICK"),
///         TreeNode::new("hat", "HAT").tone(Tone::Pink).note("NEW"),
///     ]),
///     TreeNode::new("master", "MASTER"),
/// ])
/// .selected("kick")
/// .expanded(["drums"]);
/// ```
#[derive(IntoElement)]
pub struct Tree {
    id: ElementId,
    label: SharedString,
    nodes: Rc<[TreeNode]>,
    selected: Option<SharedString>,
    on_selected_change: Option<Handler<SharedString>>,
    expanded: Vec<SharedString>,
    on_expanded_change: Option<Handler<Vec<SharedString>>>,
    width: f32,
    disabled: bool,
    om: TreeOm,
    shell: Shell<TreeReading>,
}

impl Tree {
    /// A tree of `nodes`. Assistive technology calls it `label`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        nodes: impl Into<Rc<[TreeNode]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            nodes: nodes.into(),
            selected: None,
            on_selected_change: None,
            expanded: Vec::new(),
            on_expanded_change: None,
            width: 200.0,
            disabled: false,
            om: TreeOm::new(),
            shell: Shell::default(),
        }
    }

    /// The id of the picked row.
    pub fn selected(mut self, selected: impl Into<SharedString>) -> Self {
        self.selected = Some(selected.into());
        self
    }

    /// Take over the picked row: run this with each new id, and pass it back in
    /// [`selected`](Self::selected).
    pub fn on_selected_change(
        mut self,
        on_selected_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selected_change = Some(Rc::new(on_selected_change));
        self
    }

    /// The ids of the open branches.
    pub fn expanded<I: Into<SharedString>>(
        mut self,
        expanded: impl IntoIterator<Item = I>,
    ) -> Self {
        self.expanded = expanded.into_iter().map(Into::into).collect();
        self
    }

    /// Take over the open branches: run this with each new list of ids, and pass it back in
    /// [`expanded`](Self::expanded). Without it, that is only where the tree starts.
    pub fn on_expanded_change(
        mut self,
        on_expanded_change: impl Fn(&Vec<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_expanded_change = Some(Rc::new(on_expanded_change));
        self
    }

    /// The width in pixels. The default is 200.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: TreeOm) -> Self {
        self.om = om;
        self
    }
}

/// A row in view.
#[derive(Debug, PartialEq)]
struct Row<'a> {
    node: &'a TreeNode,
    depth: usize,
    /// The index of the row it is under.
    parent: Option<usize>,
    /// Its place among the rows beside it, from 1, and how many those are.
    position: usize,
    size: usize,
}

fn rows<'a>(
    nodes: &'a [TreeNode],
    open: &[SharedString],
    depth: usize,
    parent: Option<usize>,
    rows: &mut Vec<Row<'a>>,
) {
    for (index, node) in nodes.iter().enumerate() {
        let place = rows.len();
        rows.push(Row {
            node,
            depth,
            parent,
            position: index + 1,
            size: nodes.len(),
        });
        if let Some(children) = &node.children
            && open.contains(&node.id)
        {
            self::rows(children, open, depth + 1, Some(place), rows);
        }
    }
}

/// What a key does to a tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Focus(usize),
    Open,
    Close,
    /// It is one of the tree's keys, but there is nowhere to go.
    Stay,
}

/// What the event listeners know about a row.
struct Stop {
    id: SharedString,
    /// The label in lower case.
    label: String,
    focus: FocusHandle,
    parent: Option<usize>,
    /// Whether a branch is open.
    open: Option<bool>,
    empty: bool,
}

fn travel(key: &str, index: usize, stops: &[Stop]) -> Option<Move> {
    let row = &stops[index];
    let go = |to: Option<usize>| Some(to.map_or(Move::Stay, Move::Focus));
    match key {
        "down" => go(Some(index + 1).filter(|next| *next < stops.len())),
        "up" => go(index.checked_sub(1)),
        "home" => go(Some(0)),
        "end" => go(Some(stops.len() - 1)),
        "right" => match row.open {
            Some(true) => go((!row.empty).then_some(index + 1)),
            Some(false) => Some(Move::Open),
            None => Some(Move::Stay),
        },
        "left" if row.open == Some(true) => Some(Move::Close),
        "left" => go(row.parent),
        _ => {
            // A letter goes to the next row that starts with it.
            let letter = key.to_lowercase();
            if key.chars().count() != 1 {
                return None;
            }
            (1..=stops.len())
                .map(|step| (index + step) % stops.len())
                .find(|next| stops[*next].label.starts_with(&letter))
                .map(Move::Focus)
        }
    }
}

/// Opens and closes branches.
#[derive(Clone)]
struct Branches(Bindable<Vec<SharedString>>);

impl Branches {
    fn toggle(&self, id: &SharedString, window: &mut Window, cx: &mut App) {
        let mut open = self.0.get(cx);
        if open.contains(id) {
            open.retain(|other| other != id);
        } else {
            open.push(id.clone());
        }
        self.0.set(open, window, cx);
    }
}

const HEIGHT: f32 = 17.0;

/// The space in front of a row for each branch it is in, with a line under the branch's box.
fn indent(guide: Option<gpui::Hsla>) -> AnyElement {
    drawing(12.0, HEIGHT, move |pen, _| {
        if let Some(color) = guide {
            for y in (0..HEIGHT as usize).step_by(2) {
                pen.rect(4.0, y as f32, 1.0, 1.0, color);
            }
        }
    })
    .into_any_element()
}

fn render_row(
    row: &Row,
    open: Option<bool>,
    selected: bool,
    om: TreeOm,
    control: &Control,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::of(cx);
    let TreeNode {
        label, tone, note, ..
    } = row.node;
    let (fill, text) = if control.pressed() {
        (Some(theme.pink), theme.ink)
    } else if selected {
        (Some(theme.paper), theme.ink)
    } else {
        let fill = control.hovered().then_some(theme.panel);
        (fill, theme.tone(tone.unwrap_or_default()))
    };
    // On the picked row the box and the note take the color of its text.
    let quiet = |color| if selected { text } else { color };
    let (line, edge) = (theme.line, quiet(theme.muted));
    let mark = drawing(9.0, 9.0, move |pen, _| match open {
        None => pen.rect(3.0, 3.0, 3.0, 3.0, line),
        Some(open) => {
            pen.outline(0.0, 0.0, 9.0, 9.0, edge);
            pen.rect(2.0, 4.0, 5.0, 1.0, text);
            if !open {
                pen.rect(4.0, 2.0, 1.0, 5.0, text);
            }
        }
    });
    let note = note.clone().filter(|_| om.notes);
    let element = div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(px(HEIGHT))
        .px(px(4.0))
        .text_color(text)
        .when_some(fill, |element, fill| element.bg(fill))
        .children((0..row.depth).map(|_| indent(om.guides.then_some(line))))
        .child(mark.mr(px(6.0)))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .child(Text::new(label.clone()).lowered().truncate()),
        )
        .children(note.clone().map(|note| {
            div()
                .flex()
                .flex_none()
                .ml(px(8.0))
                .child(Text::new(note).lowered().color(quiet(theme.muted)))
        }))
        .ringed(control.focus_visible(window), theme.blue);
    control
        .attach(element, cx)
        .role(Role::TreeItem)
        .aria_label(label.clone())
        .aria_level(row.depth + 1)
        .aria_position_in_set(row.position)
        .aria_size_of_set(row.size)
        .aria_selected(selected)
        .when_some(open, |element, open| element.aria_expanded(open))
        .when_some(note, |element, note| element.aria_description(note))
}

impl Regions for Tree {
    type Reading = TreeReading;

    fn shell(&mut self) -> &mut Shell<TreeReading> {
        &mut self.shell
    }
}

impl RenderOnce for Tree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            nodes,
            disabled,
            om,
            ..
        } = self;
        let on_change = self.on_selected_change;
        let on_change = on_change.map(|on_change| -> Handler<Option<SharedString>> {
            Rc::new(move |id, window, cx| {
                if let Some(id) = id {
                    on_change(id, window, cx);
                }
            })
        });
        let chosen = Bindable::new(&key(&id, "selected"), self.selected, on_change, window, cx);
        let expanded = Bindable::new(
            &key(&id, "expanded"),
            self.expanded,
            self.on_expanded_change,
            window,
            cx,
        );
        // The row that had focus last.
        let home = window.use_keyed_state(key(&id, "home"), cx, |_, _| None::<SharedString>);
        let (selected, open) = (chosen.get(cx), expanded.get(cx));
        let mut rows = Vec::new();
        self::rows(&nodes, &open, 0, None, &mut rows);

        let controls: Vec<Control> = rows
            .iter()
            .map(|row| {
                let id = (key(&id, "row"), row.node.id.clone()).into();
                Control::new(&id, disabled, window, cx)
            })
            .collect();
        // Tab stops once: at the row that had focus, or else at the picked one, or the first.
        let is_shown = |id: &&SharedString| rows.iter().any(|row| row.node.id == **id);
        let last = home.read(cx).clone();
        let stop = [&last, &selected].into_iter().flatten().find(is_shown);
        let stop = stop.or(rows.first().map(|row| &row.node.id));
        let state = |node: &TreeNode| {
            node.children
                .as_ref()
                .map(|children| (open.contains(&node.id), children.is_empty()))
        };
        let stops: Rc<[Stop]> = rows
            .iter()
            .zip(&controls)
            .map(|(row, control)| {
                control.tab_stop(stop == Some(&row.node.id), cx);
                let state = state(row.node);
                Stop {
                    id: row.node.id.clone(),
                    label: row.node.label.to_lowercase(),
                    focus: control.focus_handle(cx),
                    parent: row.parent,
                    open: state.map(|(open, _)| open),
                    empty: state.is_some_and(|(_, empty)| empty),
                }
            })
            .collect();

        let branches = Branches(expanded);
        let elements = rows.iter().zip(&controls).map(|(row, control)| {
            let open = state(row.node).map(|(open, _)| open);
            let picked = selected.as_ref() == Some(&row.node.id);
            render_row(row, open, picked, om, control, window, cx).when(!disabled, |element| {
                let (id, home) = (row.node.id.clone(), home.clone());
                let (chosen, branches) = (chosen.clone(), branches.clone());
                element
                    .on_key_down(claim_activation)
                    .on_click(move |_, window, cx| {
                        home.update(cx, |home, _| *home = Some(id.clone()));
                        chosen.set(Some(id.clone()), window, cx);
                        if open.is_some() {
                            branches.toggle(&id, window, cx);
                        }
                    })
            })
        });
        let elements: Vec<_> = elements.collect();
        let navigate = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            let index = stops.iter().position(|stop| stop.focus.is_focused(window));
            let stroke = &event.keystroke;
            // What was typed, which on some layouts differs from the key.
            let typed = stroke.key_char.as_deref().filter(|_| stroke.key.len() == 1);
            if let Some(index) = index
                && is_plain(event)
                && let Some(step) = travel(typed.unwrap_or(&stroke.key), index, &stops)
            {
                cx.stop_propagation();
                match step {
                    Move::Focus(next) => {
                        let Stop { id, focus, .. } = &stops[next];
                        home.update(cx, |home, _| *home = Some(id.clone()));
                        window.focus(focus, cx);
                    }
                    Move::Open | Move::Close => {
                        branches.toggle(&stops[index].id, window, cx);
                    }
                    Move::Stay => {}
                }
            }
        };
        let tree = div()
            .id(id)
            .role(Role::Tree)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .w(px(self.width))
            .max_w_full()
            .on_key_down(navigate)
            .children(elements);

        let reading = TreeReading {
            nodes: nodes.clone(),
            selected,
            expanded: open,
            disabled,
        };
        self.shell.wrap(&reading, tree, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes() -> [TreeNode; 3] {
        [
            TreeNode::new("src", "SRC").children([
                TreeNode::new("lib", "LIB").children([]),
                TreeNode::new("app", "APP"),
            ]),
            TreeNode::new("docs", "DOCS").children([TreeNode::new("api", "API")]),
            TreeNode::new("readme", "README"),
        ]
    }

    #[test]
    fn shows_what_is_in_open_branches_only() {
        let nodes = nodes();
        let mut shown = Vec::new();
        rows(&nodes, &["src".into(), "api".into()], 0, None, &mut shown);
        let shape: Vec<_> = shown
            .iter()
            .map(|row| {
                let place = (row.depth, row.parent, row.position, row.size);
                (row.node.id.as_ref(), place)
            })
            .collect();
        assert_eq!(
            shape,
            [
                ("src", (0, None, 1, 3)),
                ("lib", (1, Some(0), 1, 2)),
                ("app", (1, Some(0), 2, 2)),
                ("docs", (0, None, 2, 3)),
                ("readme", (0, None, 3, 3)),
            ]
        );
    }
}
