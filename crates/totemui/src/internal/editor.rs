//! One line of text that people edit: caret, selection, clipboard, undo and input methods.

use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Div, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, GlobalElementId, Hitbox, HitboxBehavior, Hsla,
    InspectorElementId, KeyDownEvent, Keystroke, LayoutId, ParentElement, Pixels, Point,
    ShapedLine, SharedString, Style, Styled, Subscription, Task, UTF16Selection, Window, div, fill,
    point, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::internal::frame::LINE_HEIGHT;
use crate::internal::pointer::{Drag, Phase, drag_sheet};
use crate::internal::state::{Handler, key};
use crate::internal::text::{TRACKING, paint_line, shape};
use crate::theme::Theme;

/// The key context of an element that takes what is typed. Shortcuts leave plain keys to it.
pub(crate) const TYPING: &str = "TotemTyping";

/// Whether focus is on something that takes what is typed.
pub(crate) fn is_typing(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .any(|context| context.contains(TYPING))
}

const BLINK: Duration = Duration::from_millis(500);

/// How many steps can be undone.
const HISTORY: usize = 100;

/// What an [`Editor`] calls and how it is limited. A component sets it anew with every render.
pub(crate) struct Setup {
    pub(crate) focus: FocusHandle,
    pub(crate) disabled: bool,
    /// The most UTF-16 code units to accept, as `maxLength` counts them.
    pub(crate) max_length: Option<usize>,
    /// Take focus when first drawn.
    pub(crate) auto_focus: bool,
    /// Runs with the new text after every edit.
    pub(crate) on_edit: Handler<SharedString>,
    /// Runs with the selected bytes whenever they change.
    pub(crate) on_select: Option<Handler<Range<usize>>>,
}

/// How far a key reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    Letter,
    Word,
    Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Move {
        reach: Reach,
        back: bool,
        extend: bool,
    },
    Delete {
        reach: Reach,
        back: bool,
    },
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
}

/// What a key does to a line of text on this platform.
fn command(stroke: &Keystroke, mac: bool) -> Option<Command> {
    let held = stroke.modifiers;
    if held.function {
        return None;
    }
    let extend = held.shift;
    let go = |reach, back| {
        Some(Command::Move {
            reach,
            back,
            extend,
        })
    };
    let delete = |reach, back| Some(Command::Delete { reach, back });
    let key = stroke.key.as_str();

    // The modifiers for words, for whole lines, and for commands.
    let (word, line, primary) = if mac {
        (held.alt, held.platform, held.platform)
    } else {
        (held.control, false, held.control)
    };
    let others = if mac {
        held.control
    } else {
        held.alt || held.platform
    };
    if !others {
        let reach = match (word, line) {
            (_, true) => Reach::Line,
            (true, _) => Reach::Word,
            _ => Reach::Letter,
        };
        match key {
            "left" => return go(reach, true),
            "right" => return go(reach, false),
            "home" => return go(Reach::Line, true),
            "end" => return go(Reach::Line, false),
            "up" if mac => return go(Reach::Line, true),
            "down" if mac => return go(Reach::Line, false),
            "delete" if !mac && extend => return Some(Command::Cut),
            "insert" if !mac && extend => return Some(Command::Paste),
            "insert" if primary => return Some(Command::Copy),
            "backspace" => return delete(reach, true),
            "delete" => return delete(reach, false),
            _ => {}
        }
    }
    if primary && !others && !(mac && held.alt) {
        return match key {
            "a" => Some(Command::SelectAll),
            "c" => Some(Command::Copy),
            "x" => Some(Command::Cut),
            "v" => Some(Command::Paste),
            "z" if extend => Some(Command::Redo),
            "z" => Some(Command::Undo),
            "y" if !mac => Some(Command::Redo),
            _ => None,
        };
    }
    // The Emacs keys that every Mac text field has.
    if mac && held.control && !held.platform && !held.alt {
        return match key {
            "a" => go(Reach::Line, true),
            "e" => go(Reach::Line, false),
            "b" => go(Reach::Letter, true),
            "f" => go(Reach::Letter, false),
            "h" => delete(Reach::Letter, true),
            "d" => delete(Reach::Letter, false),
            "k" => delete(Reach::Line, false),
            _ => None,
        };
    }
    None
}

/// The word around a byte, or the space or punctuation there.
fn word_at(text: &str, at: usize) -> Range<usize> {
    text.split_word_bound_indices()
        .map(|(start, word)| start..start + word.len())
        .find(|word| at < word.end)
        .unwrap_or_else(|| {
            let last = text.split_word_bound_indices().next_back();
            last.map_or_default(|(start, _)| start)..text.len()
        })
}

/// The place `reach` away from `at`.
fn step(text: &str, at: usize, reach: Reach, back: bool) -> usize {
    match (reach, back) {
        (Reach::Line, true) => 0,
        (Reach::Line, false) => text.len(),
        (Reach::Letter, true) => text[..at]
            .grapheme_indices(true)
            .next_back()
            .map_or_default(|(start, _)| start),
        (Reach::Letter, false) => text[at..]
            .graphemes(true)
            .next()
            .map_or(at, |letter| at + letter.len()),
        (Reach::Word, true) => text
            .unicode_word_indices()
            .map(|(start, _)| start)
            .take_while(|start| *start < at)
            .last()
            .unwrap_or(0),
        (Reach::Word, false) => text
            .unicode_word_indices()
            .map(|(start, word)| start + word.len())
            .find(|end| *end > at)
            .unwrap_or(text.len()),
    }
}

/// The start of `text` that fits in `room` UTF-16 code units, in whole letters.
fn fitting(text: &str, room: usize) -> &str {
    let mut taken = 0;
    let end = text
        .grapheme_indices(true)
        .find(|(_, letter)| {
            taken += letter.encode_utf16().count();
            taken > room
        })
        .map_or(text.len(), |(start, _)| start);
    &text[..end]
}

fn to_utf16(text: &str, at: usize) -> usize {
    text[..at].encode_utf16().count()
}

fn from_utf16(text: &str, at: usize) -> usize {
    let mut units = 0;
    text.char_indices()
        .find(|(_, letter)| {
            let before = units;
            units += letter.len_utf16();
            before >= at
        })
        .map_or(text.len(), |(start, _)| start)
}

/// Edits of one kind in a row are undone together.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Typing,
    Deleting,
    Composing,
    /// Never joins its neighbors.
    Single,
}

#[derive(Clone)]
struct Snapshot {
    text: SharedString,
    selection: Range<usize>,
}

/// The line as it was last drawn.
struct Laid {
    text: SharedString,
    origin: Point<Pixels>,
    /// Each glyph's first byte and left edge, and then the end of the line.
    stops: Vec<(usize, Pixels)>,
}

impl Laid {
    fn x(&self, at: usize) -> Pixels {
        let next = self.stops.iter().find(|(start, _)| *start >= at);
        next.or(self.stops.last()).map_or(px(0.0), |(_, x)| *x)
    }

    fn index(&self, x: Pixels) -> usize {
        let distance = |stop: &(usize, Pixels)| (stop.1 - x).abs();
        let nearest = self.stops.iter().min_by_key(|stop| distance(stop));
        nearest.map_or_default(|(start, _)| *start)
    }
}

/// A selection being dragged.
struct Sweep {
    reach: Reach,
    /// What the first click selected, and the drag never lets go of.
    anchor: Range<usize>,
}

/// The state of a line of text. Draw it with [`editor_line`].
///
/// The component around it owns the text and passes it in with every render. Text that is not
/// what the last edit left behind replaces everything, the way a new `value` does in the browser.
pub(crate) struct Editor {
    text: SharedString,
    selection: Range<usize>,
    /// Whether the caret is at the start of the selection.
    reversed: bool,
    /// What an input method is still composing.
    marked: Option<Range<usize>>,
    /// The text as of the last commit.
    committed: SharedString,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_edit: Option<Kind>,
    setup: Setup,
    on_focus: Option<Handler<bool>>,
    laid: Option<Laid>,
    /// How far the line has moved left to keep the caret in view.
    scroll: Pixels,
    sweep: Option<Sweep>,
    lit: bool,
    blink: Option<Task<()>>,
    _focus: [Subscription; 2],
}

impl Editor {
    /// The editor of the component `id`, showing `text`. Call this once, while rendering.
    pub(crate) fn keyed(
        id: &ElementId,
        text: SharedString,
        setup: Setup,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let mut first = Some(setup);
        let editor = window.use_keyed_state(key(id, "editor"), cx, |window, cx| {
            let setup = first.take().expect("state is only made once");
            Self::new(text.clone(), setup, window, cx)
        });
        editor.update(cx, |editor, _| {
            if let Some(setup) = first {
                editor.setup = setup;
            }
            editor.sync(text);
        });
        editor
    }

    fn new(text: SharedString, setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = setup.focus.clone();
        if setup.auto_focus && !setup.disabled {
            let focus = focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        Self {
            selection: text.len()..text.len(),
            reversed: false,
            marked: None,
            committed: text.clone(),
            text,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: None,
            setup,
            on_focus: None,
            laid: None,
            scroll: px(0.0),
            sweep: None,
            lit: false,
            blink: None,
            // Focus moves at the end of a frame, when it is too late to ask for another.
            _focus: [
                cx.on_focus(&focus, window, |_, window, cx| {
                    cx.defer_in(window, Self::focused);
                }),
                cx.on_blur(&focus, window, |_, window, cx| {
                    cx.defer_in(window, Self::blurred);
                }),
            ],
        }
    }

    fn sync(&mut self, text: SharedString) {
        if self.text == text {
            return;
        }
        self.selection = text.len()..text.len();
        self.reversed = false;
        self.marked = None;
        self.committed = text.clone();
        self.text = text;
        self.undo.clear();
        self.redo.clear();
        self.last_edit = None;
    }

    /// Whether some of the text is selected.
    pub(crate) fn has_selection(&self) -> bool {
        !self.selection.is_empty()
    }

    /// Whether an input method is at work. Keys belong to it until it is done.
    pub(crate) fn is_composing(&self) -> bool {
        self.marked.is_some()
    }

    /// The text, if edits changed it since the last call.
    pub(crate) fn take_change(&mut self) -> Option<SharedString> {
        if self.committed == self.text {
            return None;
        }
        self.committed = self.text.clone();
        Some(self.text.clone())
    }

    /// Run this with whether the text has focus, whenever that changes. The latest handler wins.
    pub(crate) fn on_focus(&mut self, on_focus: impl Fn(&bool, &mut Window, &mut App) + 'static) {
        self.on_focus = Some(Rc::new(on_focus));
    }

    fn focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Tab selects everything. A click has already put the caret where it wants it.
        if window.last_input_was_keyboard() && self.sweep.is_none() {
            self.select(0..self.text.len(), false, window, cx);
        }
        self.wake(cx);
        if let Some(on_focus) = self.on_focus.clone() {
            window.defer(cx, move |window, cx| on_focus(&true, window, cx));
        }
    }

    fn blurred(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.blink = None;
        self.lit = false;
        self.marked = None;
        self.sweep = None;
        self.scroll = px(0.0);
        self.last_edit = None;
        cx.notify();
        if let Some(on_focus) = self.on_focus.clone() {
            // Deferred, so that the handler may read the editor.
            window.defer(cx, move |window, cx| on_focus(&false, window, cx));
        }
    }

    /// Light the caret, and let it blink from now on.
    fn wake(&mut self, cx: &mut Context<Self>) {
        self.lit = true;
        self.blink = Some(cx.spawn(async move |editor, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;
                let blinked = editor.update(cx, |editor, cx| {
                    editor.lit = !editor.lit;
                    cx.notify();
                });
                if blinked.is_err() {
                    return;
                }
            }
        }));
        cx.notify();
    }

    fn caret(&self) -> usize {
        if self.reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    fn select(
        &mut self,
        selection: Range<usize>,
        reversed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.wake(cx);
        self.reversed = reversed && !selection.is_empty();
        if self.selection == selection {
            return;
        }
        self.selection = selection.clone();
        window.notify_text_selection_changed(&self.setup.focus);
        if let Some(on_select) = self.setup.on_select.clone() {
            on_select(&selection, window, cx);
        }
    }

    /// Move the caret to `to`, taking the selection along or leaving it.
    fn go(&mut self, to: usize, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.last_edit = None;
        if !extend {
            return self.select(to..to, false, window, cx);
        }
        let anchor = if self.reversed {
            self.selection.end
        } else {
            self.selection.start
        };
        self.select(anchor.min(to)..anchor.max(to), to < anchor, window, cx);
    }

    /// Put `text` in place of `range`, and select `selection` or the place after it.
    fn replace(
        &mut self,
        range: Range<usize>,
        text: &str,
        selection: Option<Range<usize>>,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next: SharedString = [&self.text[..range.start], text, &self.text[range.end..]]
            .concat()
            .into();
        let end = range.start + text.len();
        let selection = selection.unwrap_or(end..end);
        if next == self.text {
            return self.select(selection, false, window, cx);
        }
        if self.last_edit != Some(kind) || kind == Kind::Single {
            self.undo.push(Snapshot {
                text: self.text.clone(),
                selection: self.selection.clone(),
            });
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last_edit = Some(kind);
        self.write(next, selection, window, cx);
    }

    fn write(
        &mut self,
        text: SharedString,
        selection: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text = text.clone();
        window.notify_text_input_changed(&self.setup.focus);
        let on_edit = self.setup.on_edit.clone();
        on_edit(&text, window, cx);
        self.select(selection, false, window, cx);
    }

    fn travel(&mut self, undo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let now = Snapshot {
            text: self.text.clone(),
            selection: self.selection.clone(),
        };
        let (from, to) = if undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(snapshot) = from.pop() {
            to.push(now);
            self.last_edit = None;
            self.write(snapshot.text, snapshot.selection, window, cx);
        }
    }

    /// Shorten `text` to what may still go in place of `range`.
    fn admit<'a>(&self, text: &'a str, range: &Range<usize>) -> &'a str {
        let Some(max) = self.setup.max_length else {
            return text;
        };
        let units = |text: &str| text.encode_utf16().count();
        let kept = units(&self.text) - units(&self.text[range.clone()]);
        fitting(text, max.saturating_sub(kept))
    }

    /// Edit with a key. Returns whether it was one that edits; letters arrive as text instead.
    pub(crate) fn press(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let mac = cx.platform_info().is_mac();
        let Some(command) = command(&event.keystroke, mac) else {
            return false;
        };
        if self.is_composing() {
            return true;
        }
        let selection = self.selection.clone();
        match command {
            // Without Shift, an arrow first drops the selection on its side.
            Command::Move {
                reach: Reach::Letter,
                back,
                extend: false,
            } if !selection.is_empty() => {
                let to = if back { selection.start } else { selection.end };
                self.go(to, false, window, cx);
            }
            Command::Move {
                reach,
                back,
                extend,
            } => {
                let to = step(&self.text, self.caret(), reach, back);
                self.go(to, extend, window, cx);
            }
            Command::Delete { reach, back } => {
                let range = if selection.is_empty() {
                    let at = selection.start;
                    let to = step(&self.text, at, reach, back);
                    at.min(to)..at.max(to)
                } else {
                    selection
                };
                let kind = if reach == Reach::Letter {
                    Kind::Deleting
                } else {
                    Kind::Single
                };
                self.replace(range, "", None, kind, window, cx);
            }
            Command::SelectAll => {
                self.last_edit = None;
                self.select(0..self.text.len(), false, window, cx);
            }
            Command::Copy | Command::Cut => {
                if !selection.is_empty() {
                    let text = self.text[selection.clone()].to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    if command == Command::Cut {
                        self.replace(selection, "", None, Kind::Single, window, cx);
                    }
                }
            }
            Command::Paste => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let text = one_line(&text);
                    let text = self.admit(&text, &selection);
                    self.replace(selection, text, None, Kind::Single, window, cx);
                }
            }
            Command::Undo => self.travel(true, window, cx),
            Command::Redo => self.travel(false, window, cx),
        }
        true
    }

    /// Select with the pointer: a click places the caret, two take a word and three everything.
    /// `drag` counts from the left edge of the [`EditorLine`].
    fn drag(&mut self, drag: &Drag, window: &mut Window, cx: &mut Context<Self>) {
        if self.setup.disabled {
            return;
        }
        let at = self.index_at(px(drag.x as f32) + self.scroll);
        match drag.phase {
            Phase::Start => {
                window.request_virtual_keyboard();
                self.last_edit = None;
                let (reach, anchor) = match drag.clicks {
                    0 | 1 => {
                        self.go(at, drag.fine, window, cx);
                        let anchor = if self.reversed {
                            self.selection.end
                        } else {
                            self.selection.start
                        };
                        (Reach::Letter, anchor..anchor)
                    }
                    2 => (Reach::Word, word_at(&self.text, at)),
                    _ => (Reach::Line, 0..self.text.len()),
                };
                if reach != Reach::Letter {
                    self.select(anchor.clone(), false, window, cx);
                }
                self.sweep = Some(Sweep { reach, anchor });
            }
            Phase::Move => {
                let Some(Sweep { reach, anchor }) = &self.sweep else {
                    return;
                };
                let unit = match reach {
                    Reach::Letter => at..at,
                    Reach::Word => word_at(&self.text, at),
                    Reach::Line => return,
                };
                let range = anchor.start.min(unit.start)..anchor.end.max(unit.end);
                let reversed = unit.start < anchor.start;
                self.select(range, reversed, window, cx);
            }
            Phase::End | Phase::Lost => self.sweep = None,
        }
    }

    /// The letter boundary nearest to a place on the line.
    fn index_at(&self, x: Pixels) -> usize {
        let Some(laid) = self.laid.as_ref().filter(|laid| laid.text == self.text) else {
            return self.text.len();
        };
        let at = laid.index(x);
        let boundaries = self.text.grapheme_indices(true).map(|(start, _)| start);
        boundaries
            .chain([self.text.len()])
            .find(|boundary| *boundary >= at)
            .unwrap_or(at)
    }

    /// The bytes an input method means, or what it would replace if it does not say.
    fn target(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .map(|range| self.bytes(range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone())
    }

    fn bytes(&self, range: Range<usize>) -> Range<usize> {
        let start = from_utf16(&self.text, range.start);
        start..from_utf16(&self.text, range.end).max(start)
    }

    fn units(&self, range: &Range<usize>) -> Range<usize> {
        to_utf16(&self.text, range.start)..to_utf16(&self.text, range.end)
    }
}

/// Text as a single line, with a space for each break.
fn one_line(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.bytes(range);
        *adjusted = Some(self.units(&range));
        Some(self.text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.units(&self.selection),
            reversed: self.reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.units(range))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        self.last_edit = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Enter arrives as a line break, and a field has no use for control characters.
        let ignored = !text.is_empty() && text.chars().all(char::is_control);
        if self.setup.disabled || ignored {
            return;
        }
        let range = self.target(range);
        let kind = if self.marked.take().is_some() {
            Kind::Composing
        } else if range.is_empty() && !text.ends_with(' ') {
            Kind::Typing
        } else {
            Kind::Single
        };
        let text = one_line(text);
        let text = self.admit(&text, &range);
        self.replace(range, text, None, kind, window, cx);
        if kind == Kind::Composing {
            self.last_edit = None;
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.setup.disabled {
            return;
        }
        let range = self.target(range);
        let start = range.start;
        self.marked = (!text.is_empty()).then(|| start..start + text.len());
        let selected = selected.map(|range| {
            let from = from_utf16(text, range.start);
            start + from..start + from_utf16(text, range.end).max(from)
        });
        self.replace(range, text, selected, Kind::Composing, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let laid = self.laid.as_ref().filter(|laid| laid.text == self.text)?;
        let range = self.bytes(range);
        let (left, right) = (laid.x(range.start), laid.x(range.end));
        Some(Bounds::new(
            bounds.origin + point(left - self.scroll, px(0.0)),
            size(right - left, bounds.size.height),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let laid = self.laid.as_ref()?;
        let at = self.index_at(point.x - laid.origin.x + self.scroll);
        Some(to_utf16(&self.text, at))
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.bytes(range);
        self.last_edit = None;
        self.select(range, false, window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        !self.setup.disabled
    }
}

/// The text of an [`Editor`], for a flex row to give its spare width. The pointer selects in it.
/// Draw it inside the element that has the focus handle, and send that element's keys to
/// [`Editor::press`].
pub(crate) fn editor_line(
    id: &ElementId,
    editor: &Entity<Editor>,
    placeholder: SharedString,
    caret: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let enabled = !editor.read(cx).setup.disabled;
    let sheet = drag_sheet(id, enabled, window, cx, {
        let editor = editor.clone();
        move |drag, window, cx| editor.update(cx, |editor, cx| editor.drag(drag, window, cx))
    });
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h(px(LINE_HEIGHT))
        .child(sheet)
        .child(EditorLine {
            editor: editor.clone(),
            placeholder,
            caret,
            theme: Theme::of(cx),
        })
}

/// One line of text and its caret, moved sideways to keep the caret in view.
struct EditorLine {
    editor: Entity<Editor>,
    placeholder: SharedString,
    caret: Hsla,
    /// Read while rendering. In a deferred layer, such as a dialog, painting comes after the
    /// `ThemeScope` around it has closed.
    theme: Rc<Theme>,
}

/// Whole pixels, so that glyphs land on the grid however far the line has moved.
fn scrolled(scroll: Pixels, caret: Pixels, width: Pixels, room: Pixels) -> Pixels {
    let room = (room - px(1.0)).max(px(0.0));
    let scroll = scroll.min((width - room).max(px(0.0)));
    scroll.max(caret - room).min(caret).round()
}

impl Element for EditorLine {
    type RequestLayoutState = ();
    type PrepaintState = (ShapedLine, Hitbox);

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            size: size(relative(1.0).into(), px(LINE_HEIGHT).into()),
            min_size: size(px(0.0).into(), px(LINE_HEIGHT).into()),
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> (ShapedLine, Hitbox) {
        let text = self.editor.read(cx).text.clone();
        let line = shape(text.clone(), window);
        let glyphs = line.runs.iter().flat_map(|run| run.glyphs.iter());
        let mut stops: Vec<(usize, Pixels)> = glyphs
            .enumerate()
            .map(|(count, glyph)| (glyph.index, glyph.position.x + px(TRACKING) * count as f32))
            .collect();
        let end = line.width + px(TRACKING) * stops.len() as f32;
        stops.push((text.len(), end));
        let laid = Laid {
            text: text.clone(),
            origin: bounds.origin,
            stops,
        };
        self.editor.update(cx, |editor, _| {
            if editor.setup.focus.is_focused(window) {
                let caret = laid.x(editor.caret());
                editor.scroll = scrolled(editor.scroll, caret, end, bounds.size.width);
            }
            editor.laid = Some(laid);
        });
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let shown = if text.is_empty() {
            shape(self.placeholder.clone(), window)
        } else {
            line
        };
        (shown, hitbox)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        (line, hitbox): &mut (ShapedLine, Hitbox),
        window: &mut Window,
        cx: &mut App,
    ) {
        let theme = self.theme.clone();
        let editor = self.editor.read(cx);
        let (focus, disabled) = (editor.setup.focus.clone(), editor.setup.disabled);
        let focused = !disabled && focus.is_focused(window);
        let origin = window.pixel_snap_point(bounds.origin) - point(editor.scroll, px(0.0));
        let place = |at: usize| editor.laid.as_ref().map_or(px(0.0), |laid| laid.x(at));
        // A box over some of the letters, the height of the line.
        let cover = |range: &Range<usize>| {
            let (left, right) = (place(range.start), place(range.end));
            Bounds::new(
                origin + point(left, px(0.0)),
                size(right - left, px(LINE_HEIGHT)),
            )
        };
        let selected = (focused && editor.has_selection()).then(|| cover(&editor.selection));
        let marked = editor.marked.as_ref().map(cover);
        let caret = (focused && editor.lit && !editor.has_selection()).then(|| {
            let at = origin + point(place(editor.caret()), px(0.0));
            Bounds::new(at, size(px(1.0), px(LINE_HEIGHT)))
        });
        let color = if editor.text.is_empty() {
            theme.muted
        } else {
            window.text_style().color
        };

        let mask = |bounds| Some(gpui::ContentMask { bounds });
        window.with_content_mask(mask(bounds), |window| {
            let height = px(LINE_HEIGHT);
            paint_line(line, origin, height, TRACKING, color, window);
            if let Some(selected) = selected {
                window.with_content_mask(mask(selected), |window| {
                    window.paint_quad(fill(selected, theme.blue));
                    paint_line(line, origin, height, TRACKING, theme.ink, window);
                });
            }
            if let Some(mut marked) = marked {
                marked.origin.y += height - px(1.0);
                marked.size.height = px(1.0);
                window.paint_quad(fill(marked, color));
            }
            if let Some(caret) = caret {
                window.paint_quad(fill(caret, self.caret));
            }
        });
        if !disabled {
            window.set_cursor_style(CursorStyle::IBeam, hitbox);
            let handler = ElementInputHandler::new(bounds, self.editor.clone());
            window.handle_input(&focus, handler, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(source: &'static str, mac: bool) -> Option<Command> {
        command(&Keystroke::parse(source).unwrap(), mac)
    }

    fn go(reach: Reach, back: bool, extend: bool) -> Option<Command> {
        Some(Command::Move {
            reach,
            back,
            extend,
        })
    }

    #[test]
    fn keys_do_what_the_platform_does() {
        assert_eq!(keys("shift-left", true), go(Reach::Letter, true, true));
        assert_eq!(keys("alt-right", true), go(Reach::Word, false, false));
        assert_eq!(keys("ctrl-right", false), go(Reach::Word, false, false));
        assert_eq!(keys("cmd-left", true), go(Reach::Line, true, false));
        assert_eq!(keys("ctrl-e", true), go(Reach::Line, false, false));
        assert_eq!(keys("up", true), go(Reach::Line, true, false));
        assert_eq!(keys("up", false), None);
        let word = Command::Delete {
            reach: Reach::Word,
            back: true,
        };
        assert_eq!(keys("alt-backspace", true), Some(word));
        assert_eq!(keys("ctrl-backspace", false), Some(word));
        assert_eq!(keys("cmd-shift-z", true), Some(Command::Redo));
        assert_eq!(keys("ctrl-y", false), Some(Command::Redo));
        assert_eq!(keys("ctrl-a", false), Some(Command::SelectAll));
        // These belong to the app or arrive as text.
        for key in ["a", "shift-a", "enter", "tab", "escape", "cmd-s", "alt-a"] {
            assert_eq!(keys(key, true), None, "{key}");
        }
    }

    #[test]
    fn steps_by_letters_words_and_lines() {
        let text = "one  two e\u{301}!";
        assert_eq!(step(text, 0, Reach::Letter, true), 0);
        assert_eq!(step(text, text.len(), Reach::Letter, false), text.len());
        assert_eq!(step(text, 9, Reach::Letter, false), 12);
        assert_eq!(step(text, 12, Reach::Letter, true), 9);
        assert_eq!(step(text, 0, Reach::Word, false), 3);
        assert_eq!(step(text, 3, Reach::Word, false), 8);
        assert_eq!(step(text, 8, Reach::Word, true), 5);
        assert_eq!(step(text, 5, Reach::Word, true), 0);
        assert_eq!(step(text, 5, Reach::Line, false), text.len());
    }

    #[test]
    fn finds_the_word_at_a_place() {
        assert_eq!(word_at("one two", 1), 0..3);
        assert_eq!(word_at("one two", 3), 3..4);
        assert_eq!(word_at("one two", 7), 4..7);
        assert_eq!(word_at("", 0), 0..0);
    }

    #[test]
    fn counts_as_input_methods_do() {
        let text = "a🚀é";
        assert_eq!(to_utf16(text, 5), 3);
        assert_eq!(from_utf16(text, 3), 5);
        assert_eq!(from_utf16(text, 9), text.len());
        assert_eq!(fitting(text, 2), "a");
        assert_eq!(fitting(text, 3), "a🚀");
        assert_eq!(fitting(text, 9), text);
    }

    #[test]
    fn the_caret_stays_in_view() {
        let scroll = |scroll, caret| scrolled(px(scroll), px(caret), px(300.0), px(101.0));
        assert_eq!(scroll(0.0, 50.0), px(0.0));
        assert_eq!(scroll(0.0, 150.0), px(50.0));
        assert_eq!(scroll(50.0, 20.0), px(20.0));
        // No empty space at the end once text goes away.
        assert_eq!(scroll(250.0, 300.0), px(200.0));
        assert_eq!(scrolled(px(20.0), px(30.0), px(30.0), px(101.0)), px(0.0));
    }
}
