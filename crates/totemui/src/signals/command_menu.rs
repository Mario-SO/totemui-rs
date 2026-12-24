use std::cmp::Reverse;
use std::rc::Rc;

use gpui::{
    App, ElementId, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div,
    point, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, DISABLED_OPACITY};
use crate::internal::editor::{Editor, Setup, TYPING, editor_line};
use crate::internal::frame::{LINE_HEIGHT, Regions, Shell};
use crate::internal::state::{Handler, key};
use crate::internal::text::Text;
use crate::readouts::Binding;
use crate::theme::Theme;
use crate::types::Face;

/// One entry of a [`CommandMenu`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    /// What `on_select` receives. Unique within a menu.
    pub id: SharedString,
    /// The text on the row.
    pub label: SharedString,
    /// The heading it belongs under.
    pub group: Option<SharedString>,
    /// More words to find it by.
    pub keywords: SharedString,
    /// Shown at the end of the row. Pair them with [`Bindings`](crate::Bindings) to make them
    /// work.
    pub keys: Vec<SharedString>,
    /// The color of the keys.
    pub face: Face,
    /// Whether it cannot run.
    pub disabled: bool,
}

impl Command {
    /// A command that says `label`.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            group: None,
            keywords: SharedString::default(),
            keys: Vec::new(),
            face: Face::Blue,
            disabled: false,
        }
    }

    /// Put it under a heading, together with the other commands of this group.
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Add words to find it by, which the row does not show.
    pub fn keywords(mut self, keywords: impl Into<SharedString>) -> Self {
        self.keywords = keywords.into();
        self
    }

    /// Name the key that does the same, or the keys to press together.
    pub fn keys<K: Into<SharedString>>(mut self, keys: impl IntoIterator<Item = K>) -> Self {
        self.keys = keys.into_iter().map(Into::into).collect();
        self
    }

    /// The color of the keys. The default is blue.
    pub fn face(mut self, face: Face) -> Self {
        self.face = face;
        self
    }

    /// Keep it from running.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// What a [`CommandMenu`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandMenuReading {
    /// What was typed.
    pub query: SharedString,
    /// The commands in the list, best match first.
    pub matches: Vec<Command>,
    /// The command Enter would run.
    pub active: Option<Command>,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// A command matching a query.
struct Found {
    /// The command's place among all of them.
    command: usize,
    score: i64,
    /// The first byte of each matching letter of its label.
    at: Vec<usize>,
}

/// A label's letters in lower case, each with the byte it came from.
fn folded(label: &str) -> Vec<(usize, char)> {
    label
        .char_indices()
        .flat_map(|(at, letter)| letter.to_lowercase().map(move |lower| (at, lower)))
        .collect()
}

/// How well a label matches, and which letters do. Whole words beat letters scattered along it.
fn matching(label: &str, query: &str) -> Option<(i64, Vec<usize>)> {
    let label = folded(label);
    let query: Vec<char> = query.chars().collect();
    let whole = label
        .windows(query.len())
        .position(|part| part.iter().map(|(_, letter)| letter).eq(&query));
    let (score, places) = if let Some(whole) = whole {
        let is_word = |letter: char| letter.is_alphabetic() || letter.is_ascii_digit();
        let starts = whole == 0 || !is_word(label[whole - 1].1);
        let score = if starts { 300 } else { 200 };
        let places: Vec<usize> = (whole..whole + query.len()).collect();
        (score - whole as i64, places)
    } else {
        let mut places: Vec<usize> = Vec::new();
        for letter in query.into_iter().filter(|letter| *letter != ' ') {
            let from = places.last().map_or_default(|last| last + 1);
            let next = label[from..].iter().position(|(_, other)| *other == letter);
            places.push(from + next?);
        }
        let spread = places.last()? - places.first()?;
        (100 - spread as i64, places)
    };
    let mut at: Vec<usize> = places.into_iter().map(|place| label[place].0).collect();
    at.dedup();
    Some((score, at))
}

/// The commands that match `query`, best first. An empty query matches all of them.
fn search(commands: &[Command], query: &str) -> Vec<Found> {
    let all = commands.iter().enumerate();
    let mut found: Vec<Found> = all
        .filter_map(
            |(
                command,
                Command {
                    label, keywords, ..
                },
            )| {
                let (score, at) = if query.is_empty() {
                    (0, Vec::new())
                } else if let Some(matching) = matching(label, query) {
                    matching
                } else if keywords.to_lowercase().contains(query) {
                    (0, Vec::new())
                } else {
                    return None;
                };
                Some(Found { command, score, at })
            },
        )
        .collect();
    found.sort_by_key(|found| Reverse(found.score));
    found
}

/// A heading and what is under it. Without a name there is no heading.
struct Section {
    name: Option<SharedString>,
    items: Vec<Found>,
}

/// Groups keep their first position. A search ranks across them instead.
fn sections(commands: &[Command], query: &str) -> Vec<Section> {
    let found = search(commands, query);
    if !query.is_empty() {
        return vec![Section {
            name: None,
            items: found,
        }];
    }
    let mut sections: Vec<Section> = Vec::new();
    for item in found {
        let name = &commands[item.command].group;
        match sections.iter_mut().find(|section| section.name == *name) {
            Some(section) => section.items.push(item),
            None => sections.push(Section {
                name: name.clone(),
                items: vec![item],
            }),
        }
    }
    sections
}

const ROW: f32 = 22.0;
const HEADING: f32 = 6.0 + LINE_HEIGHT + 2.0;

/// How far to scroll a list that shows `room` pixels, so that a row is in view.
fn reveal(scroll: f32, top: f32, room: f32) -> f32 {
    scroll.min(top).max(top + ROW - room)
}

/// What a menu remembers.
#[derive(Default)]
struct Memory {
    query: SharedString,
    /// The active command's place among those that can run.
    index: usize,
    scroll: ScrollHandle,
    /// The query and the index that the list has scrolled for.
    revealed: (SharedString, usize),
}

/// A field that finds commands and runs them.
///
/// Up and Down move along the matches, and Enter or a click runs one. Matches at the start of a
/// word come first, then those inside a word, then letters scattered along the label, and last
/// those found by their keywords.
///
/// ```
/// use totemui::{Command, CommandMenu, Face};
///
/// let menu = CommandMenu::new("palette", "Commands", [
///     Command::new("play", "PLAY").group("TRANSPORT").keys(["SPACE"]).face(Face::Green),
///     Command::new("copy", "DUPLICATE TRACK").group("TRACK").keywords("copy"),
/// ])
/// .on_select(|id, _, _| println!("running {id}"));
/// ```
#[derive(IntoElement)]
pub struct CommandMenu {
    id: ElementId,
    label: SharedString,
    commands: Rc<[Command]>,
    on_select: Option<Handler<SharedString>>,
    placeholder: SharedString,
    empty: SharedString,
    rows: usize,
    width: f32,
    auto_focus: bool,
    disabled: bool,
    shell: Shell<CommandMenuReading>,
}

impl CommandMenu {
    /// A menu of `commands`. Assistive technology calls it `label`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        commands: impl Into<Rc<[Command]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            commands: commands.into(),
            on_select: None,
            placeholder: "TYPE A COMMAND".into(),
            empty: "NO MATCH".into(),
            rows: 8,
            width: 280.0,
            auto_focus: false,
            disabled: false,
            shell: Shell::default(),
        }
    }

    /// Run this with the id of the command that was picked.
    pub fn on_select(
        mut self,
        on_select: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(on_select));
        self
    }

    /// What to show while nothing is typed. The default is "TYPE A COMMAND".
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// What to show when nothing matches. The default is "NO MATCH".
    pub fn empty(mut self, empty: impl Into<SharedString>) -> Self {
        self.empty = empty.into();
        self
    }

    /// How many rows to make room for. The rest scroll. The default is 8.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    /// The width in pixels. The default is 280.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Take focus when the menu first appears.
    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Regions for CommandMenu {
    type Reading = CommandMenuReading;

    fn shell(&mut self) -> &mut Shell<CommandMenuReading> {
        &mut self.shell
    }
}

/// Runs commands, and starts the menu over.
#[derive(Clone)]
struct Runner {
    memory: Entity<Memory>,
    on_select: Option<Handler<SharedString>>,
}

impl Runner {
    fn run(&self, id: &SharedString, window: &mut Window, cx: &mut App) {
        self.memory.update(cx, |memory, cx| {
            memory.query = SharedString::default();
            memory.index = 0;
            cx.notify();
        });
        if let Some(on_select) = &self.on_select {
            on_select(id, window, cx);
        }
    }

    fn point_at(&self, index: usize, cx: &mut App) {
        self.memory.update(cx, |memory, cx| {
            if memory.index != index {
                memory.index = index;
                cx.notify();
            }
        });
    }
}

/// The row of a command. `index` is its place among those that can run.
fn row(
    id: ElementId,
    command: &Command,
    found: &Found,
    index: Option<usize>,
    is_active: bool,
    runner: &Runner,
    theme: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let mut label = Text::new(command.label.clone()).lowered().truncate();
    if !found.at.is_empty() {
        let color = if is_active { theme.ink } else { theme.blue };
        label = label.marked(found.at.clone(), color, is_active);
    }
    let keys = match command.keys.as_slice() {
        [] => None,
        [key] => Some(Binding::key(key.clone())),
        keys => Some(Binding::chord(keys.iter().cloned())),
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .h(px(ROW))
        .px(px(8.0))
        .role(Role::ListBoxOption)
        .aria_label(command.label.clone())
        .aria_selected(is_active)
        .when(is_active, |row| {
            row.bg(theme.paper)
                .text_color(theme.ink)
                .aria_active_descendant()
        })
        .when(command.disabled, |row| row.opacity(DISABLED_OPACITY))
        .child(div().flex().min_w_0().child(label))
        .children(keys.map(|keys| keys.face(command.face)))
        .when_some(index, |row, index| {
            let (hover, click, id) = (runner.clone(), runner.clone(), command.id.clone());
            row.cursor_pointer()
                .on_mouse_move(move |_, _, cx| hover.point_at(index, cx))
                .on_click(move |_, window, cx| click.run(&id, window, cx))
        })
}

impl RenderOnce for CommandMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx).clone();
        let Self { id, disabled, .. } = self;
        let commands = self.commands;
        let control = Control::new(&id, disabled, window, cx);
        let memory = window.use_keyed_state(key(&id, "memory"), cx, |_, _| Memory::default());
        let Memory {
            query,
            index,
            scroll,
            revealed,
        } = memory.read(cx);
        let (query, index, scroll) = (query.clone(), *index, scroll.clone());
        let revealed = *revealed == (query.clone(), index);

        let needle = query.trim().to_lowercase();
        let sections = sections(&commands, &needle);
        let order = || sections.iter().flat_map(|section| &section.items);
        let usable: Vec<usize> = order()
            .map(|found| found.command)
            .filter(|command| !commands[*command].disabled)
            .collect();
        let index = index.min(usable.len().saturating_sub(1));
        let active = usable.get(index).copied();
        let is_empty = order().next().is_none();

        // Only when the choice moves, so that the list can be scrolled away from it.
        if !revealed {
            memory.update(cx, |memory, _| memory.revealed = (query.clone(), index));
            let mut top = 0.0;
            let mut height = 0.0;
            for section in &sections {
                height += if section.name.is_some() { HEADING } else { 0.0 };
                for item in &section.items {
                    if Some(item.command) == active {
                        top = height;
                    }
                    height += ROW;
                }
            }
            let from = -scroll.offset().y.as_f32();
            let room = (self.rows.max(1) as f32 * ROW).min(height);
            let to = if index == 0 {
                0.0
            } else {
                reveal(from, top, room)
            };
            scroll.set_offset(point(px(0.0), px(-to)));
        }

        let runner = Runner {
            memory: memory.clone(),
            on_select: self.on_select,
        };
        let focus = control.focus_handle(cx);
        let focused = !disabled && focus.is_focused(window) && window.is_window_active();
        let setup = Setup {
            focus,
            disabled,
            max_length: None,
            auto_focus: self.auto_focus,
            on_edit: Rc::new(move |text, _, cx| {
                memory.update(cx, |memory, cx| {
                    memory.query = text.clone();
                    memory.index = 0;
                    cx.notify();
                });
            }),
            on_select: None,
        };
        let editor = Editor::keyed(&id, query.clone(), setup, window, cx);

        let border = if control.pressed() {
            theme.pink
        } else if focused {
            theme.blue
        } else if control.hovered() {
            theme.muted
        } else {
            theme.line
        };
        let placeholder = self.placeholder;
        let line = editor_line(&id, &editor, placeholder.clone(), theme.pink, window, cx);
        let field = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.0))
            .h(px(27.0))
            .px(px(8.0))
            .border_b(px(1.0))
            .border_color(theme.line)
            .child(Text::new(">").color(theme.pink))
            .child(line.top(px(1.0)));

        let list = div()
            .id(key(&id, "list"))
            .role(Role::ListBox)
            .aria_label(self.label.clone())
            .flex()
            .flex_col()
            .max_h(px(self.rows.max(1) as f32 * ROW))
            .overflow_x_hidden()
            .map(|list| {
                if disabled {
                    list.overflow_y_hidden()
                } else {
                    list.overflow_y_scroll()
                }
            })
            .track_scroll(&scroll)
            // The field keeps focus, and the page stays where it is.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .children(sections.iter().enumerate().map(|(count, section)| {
                let rows = section.items.iter().map(|found| {
                    let command = &commands[found.command];
                    let place = usable.iter().position(|other| *other == found.command);
                    row(
                        (key(&id, "option"), command.id.clone()).into(),
                        command,
                        found,
                        place.filter(|_| !disabled),
                        Some(found.command) == active,
                        &runner,
                        &theme,
                    )
                });
                let group = div().flex().flex_col().flex_none().children(rows);
                let Some(name) = &section.name else {
                    return group.into_any_element();
                };
                let heading = div()
                    .px(px(8.0))
                    .pt(px(6.0))
                    .pb(px(2.0))
                    .child(Text::new(name.clone()).color(theme.muted));
                div()
                    .id((key(&id, "group"), count.to_string()))
                    .role(Role::Group)
                    .aria_label(name.clone())
                    .flex()
                    .flex_col()
                    .flex_none()
                    .child(heading)
                    .child(group)
                    .into_any_element()
            }));

        let empty = is_empty.then(|| {
            div()
                .id(key(&id, "empty"))
                .role(Role::Status)
                .aria_label(self.empty.clone())
                .px(px(8.0))
                .pt(px(6.0))
                .pb(px(4.0))
                .child(Text::new(self.empty).color(theme.muted))
        });

        let menu = div()
            .flex()
            .flex_col()
            .w(px(self.width))
            .max_w_full()
            .border(px(1.0))
            .border_color(border)
            .bg(theme.ink)
            .child(field)
            .child(list)
            .children(empty);
        let ran = active.map(|command| commands[command].id.clone());
        let menu = control
            .attach(menu, cx)
            .role(Role::ComboBox)
            .aria_label(self.label)
            .aria_value(query.clone())
            .aria_placeholder(placeholder)
            .aria_expanded(!is_empty)
            .when(!disabled, |menu| {
                menu.cursor_default().key_context(TYPING).on_key_down({
                    let count = usable.len();
                    move |event, window, cx| {
                        let composing = editor.read(cx).is_composing();
                        if let Some(active) = &ran
                            && !composing
                        {
                            cx.stop_propagation();
                            match event.keystroke.key.as_str() {
                                "down" => return runner.point_at((index + 1) % count, cx),
                                "up" => return runner.point_at((index + count - 1) % count, cx),
                                "enter" => return runner.run(active, window, cx),
                                _ => cx.propagate(),
                            }
                        }
                        if editor.update(cx, |editor, cx| editor.press(event, window, cx)) {
                            cx.stop_propagation();
                        }
                    }
                })
            });

        let reading = CommandMenuReading {
            query,
            matches: order()
                .map(|found| commands[found.command].clone())
                .collect(),
            active: active.map(|command| commands[command].clone()),
            disabled,
        };
        self.shell.wrap(&reading, menu, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_beat_scattered_letters() {
        assert_eq!(matching("PEN TOOL", "pen"), Some((300, vec![0, 1, 2])));
        assert_eq!(matching("OPEN FILE", "file"), Some((295, vec![5, 6, 7, 8])));
        assert_eq!(matching("OPEN FILE", "pen"), Some((199, vec![1, 2, 3])));
        assert_eq!(matching("OPEN FILE", "ofl"), Some((93, vec![0, 5, 7])));
        assert_eq!(matching("OPEN FILE", "o f"), Some((95, vec![0, 5])));
        assert_eq!(matching("OPEN FILE", "fo"), None);
        assert_eq!(matching("", "a"), None);
    }

    #[test]
    fn marks_letters_that_change_length_in_lower_case() {
        assert_eq!(matching("İ ÜBER", "über"), Some((297, vec![3, 5, 6, 7])));
    }

    #[test]
    fn groups_keep_their_first_position() {
        let commands = [
            Command::new("a", "A").group("ONE"),
            Command::new("b", "B"),
            Command::new("c", "C").group("ONE"),
        ];
        let names = |query: &str| -> Vec<(Option<SharedString>, Vec<usize>)> {
            sections(&commands, query)
                .into_iter()
                .map(|section| {
                    let items = section.items.iter().map(|found| found.command);
                    (section.name.clone(), items.collect())
                })
                .collect()
        };
        assert_eq!(
            names(""),
            [(Some("ONE".into()), vec![0, 2]), (None, vec![1])]
        );
        assert_eq!(names("c"), [(None, vec![2])]);
    }

    #[test]
    fn scrolls_no_further_than_it_has_to() {
        assert_eq!(reveal(0.0, 22.0, 66.0), 0.0);
        assert_eq!(reveal(0.0, 66.0, 66.0), 22.0);
        assert_eq!(reveal(44.0, 22.0, 66.0), 22.0);
    }
}
