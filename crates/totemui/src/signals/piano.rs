use std::rc::Rc;

use gpui::{
    AccessibleAction, App, CursorStyle, ElementId, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, DISABLED_OPACITY, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::pixels::drawing;
use crate::internal::pointer::{Drag, Phase, drag_sheet, hover_sheet};
use crate::internal::range::{expect, pixels, require};
use crate::internal::state::{Handler, key, on_blur};
use crate::internal::text::{Text, shape_plain};
use crate::theme::Theme;
use crate::types::EditSource;

/// A note a [`Piano`] just started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PianoNote {
    /// Its MIDI number, where 60 is C4.
    pub note: u8,
    /// How hard, from 0 to 1. Lower on a key is harder.
    pub velocity: f64,
    /// What is holding the key.
    pub source: EditSource,
}

/// What a [`Piano`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PianoReading {
    /// The first note.
    pub from: u8,
    /// The last note.
    pub to: u8,
    /// The notes that are down, lowest first.
    pub notes: Vec<u8>,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The names on the keys of a [`Piano`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PianoNames {
    /// Bare keys.
    #[default]
    Off,
    /// A letter on every white key.
    Naturals,
    /// The name and octave of every C.
    Octaves,
}

impl From<bool> for PianoNames {
    fn from(on: bool) -> Self {
        if on { Self::Naturals } else { Self::Off }
    }
}

/// The optional parts of a [`Piano`]. All are off by default.
#[derive(Clone, Copy, Debug, Default)]
pub struct PianoOm {
    names: PianoNames,
}

impl PianoOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Name the keys. `true` names the white ones.
    pub fn names(mut self, names: impl Into<PianoNames>) -> Self {
        self.names = names.into();
        self
    }
}

/// A keyboard for playing notes.
///
/// A drag glides from key to key. The left and right arrow keys move by a note, up and down by an
/// octave, and Home and End to the ends. Enter and Space play for as long as they are down.
///
/// Every note that starts also stops: a note is let go of if the piano is disabled or removed, or
/// if the window loses focus.
///
/// ```
/// use totemui::{Piano, PianoNames, PianoOm};
///
/// let keys = Piano::new("keys", "Keys")
///     .range(48, 72)
///     .active([60, 64, 67])
///     .on_note_on(|hit, _, _| println!("{} at {}", hit.note, hit.velocity))
///     .on_note_off(|note, _, _| println!("{note} off"))
///     .om(PianoOm::new().names(PianoNames::Octaves));
/// ```
///
/// # Panics
///
/// If the first note is not below the last, the last is above 127, or a size is not finite.
#[derive(IntoElement)]
pub struct Piano {
    id: ElementId,
    label: SharedString,
    from: u8,
    to: u8,
    active: Vec<u8>,
    cell: f32,
    height: f32,
    disabled: bool,
    on_note_on: Option<Handler<PianoNote>>,
    on_note_off: Option<Handler<u8>>,
    om: PianoOm,
    shell: Shell<PianoReading>,
}

impl Piano {
    /// A piano from C4 to E5.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            from: 60,
            to: 76,
            active: Vec::new(),
            cell: 18.0,
            height: 72.0,
            disabled: false,
            on_note_on: None,
            on_note_off: None,
            om: PianoOm::new(),
            shell: Shell::default(),
        }
    }

    /// The first and last notes as MIDI numbers. A black key at an end brings in its neighbor.
    pub fn range(mut self, from: u8, to: u8) -> Self {
        (self.from, self.to) = (from, to);
        self
    }

    /// The notes held somewhere else, such as a MIDI input or a sequence.
    pub fn active(mut self, active: impl IntoIterator<Item = u8>) -> Self {
        self.active = active.into_iter().collect();
        self
    }

    /// Run this as a note starts.
    pub fn on_note_on(
        mut self,
        on_note_on: impl Fn(&PianoNote, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_note_on = Some(Rc::new(on_note_on));
        self
    }

    /// Run this as a note stops.
    pub fn on_note_off(
        mut self,
        on_note_off: impl Fn(&u8, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_note_off = Some(Rc::new(on_note_off));
        self
    }

    /// The width of a white key in pixels, with the gap after it. The default is 18.
    pub fn cell(mut self, cell: f32) -> Self {
        self.cell = cell;
        self
    }

    /// The height in pixels. The default is 72.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: PianoOm) -> Self {
        self.om = om;
        self
    }
}

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

fn letter(note: u8) -> &'static str {
    NAMES[usize::from(note % 12)]
}

fn name(note: u8) -> String {
    format!("{}{}", letter(note), i16::from(note / 12) - 1)
}

fn is_black(note: u8) -> bool {
    letter(note).len() > 1
}

/// Where the keys are.
#[derive(Clone, Copy)]
struct Keys {
    first: u8,
    last: u8,
    side: f32,
    height: f32,
}

impl Keys {
    /// The white keys below `note`.
    fn whites(self, note: u8) -> f32 {
        (self.first..note).filter(|note| !is_black(*note)).count() as f32
    }

    /// The left edge, the width and the height of a key.
    fn place(self, note: u8) -> (f32, f32, f32) {
        let left = self.whites(note) * self.side;
        if is_black(note) {
            let left = left - (self.side * 0.3).round() - 1.0;
            let width = (self.side * 0.6).round() + 1.0;
            (left, width, (self.height * 0.6).round())
        } else {
            (left, self.side - 1.0, self.height)
        }
    }

    /// The key under a point, and how far down it the point is, from 0 to 1.
    fn at(self, x: f64, y: f64) -> Option<(u8, f64)> {
        let hit = |note: u8| {
            let (left, width, height) = self.place(note);
            let across = x - f64::from(left);
            let inside = (0.0..f64::from(width)).contains(&across);
            let depth = y / f64::from(height);
            (inside && (0.0..1.0).contains(&depth)).then_some((note, depth))
        };
        // The black keys lie on top.
        let notes = || self.first..=self.last;
        let black = notes().filter(|note| is_black(*note)).find_map(hit);
        black.or_else(|| notes().filter(|note| !is_black(*note)).find_map(hit))
    }

    /// Where a key on the computer goes from `note`, if it is one that moves.
    fn press(self, key: &str, note: u8) -> Option<u8> {
        let next = match key {
            "left" => note.checked_sub(1),
            "right" => note.checked_add(1),
            "up" => note.checked_add(12),
            "down" => note.checked_sub(12),
            "home" => Some(self.first),
            "end" => Some(self.last),
            _ => return None,
        };
        let inside = next.filter(|next| (self.first..=self.last).contains(next));
        Some(inside.unwrap_or(note))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Pointer,
    Key,
}

/// The notes this piano holds down. The pointer and the keyboard hold at most one each.
struct Hands {
    pointer: Option<u8>,
    key: Option<u8>,
    hovered: Option<u8>,
    /// The handler as of the last render, for when the piano itself goes away.
    on_note_off: Option<Handler<u8>>,
    _subscriptions: [Subscription; 2],
}

impl Hands {
    fn notes(&self) -> Vec<u8> {
        let mut notes: Vec<u8> = self.pointer.into_iter().chain(self.key).collect();
        notes.dedup();
        notes
    }

    fn let_go(&mut self) -> Vec<u8> {
        let notes = self.notes();
        (self.pointer, self.key) = (None, None);
        notes
    }
}

/// Starts and stops notes.
#[derive(Clone)]
struct Player {
    hands: Entity<Hands>,
    on_note_on: Option<Handler<PianoNote>>,
}

impl Player {
    fn new(
        id: &ElementId,
        on_note_on: Option<Handler<PianoNote>>,
        on_note_off: Option<Handler<u8>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let hands = window.use_keyed_state(key(id, "hands"), cx, |window, cx| Hands {
            pointer: None,
            key: None,
            hovered: None,
            on_note_off: None,
            _subscriptions: [
                cx.on_release_in(window, |hands: &mut Hands, window, cx| {
                    let notes = hands.let_go();
                    if let Some(on_note_off) = &hands.on_note_off {
                        for note in notes {
                            on_note_off(&note, window, cx);
                        }
                    }
                }),
                // A window that loses focus never hears the key come up.
                cx.observe_window_activation(window, |hands: &mut Hands, window, cx| {
                    if window.is_window_active() {
                        return;
                    }
                    let notes = hands.let_go();
                    cx.notify();
                    if let Some(on_note_off) = hands.on_note_off.clone() {
                        window.defer(cx, move |window, cx| {
                            for note in notes {
                                on_note_off(&note, window, cx);
                            }
                        });
                    }
                }),
            ],
        });
        hands.update(cx, |hands, _| hands.on_note_off = on_note_off);
        Self { hands, on_note_on }
    }

    /// Move the owner to another key, or off the keys.
    fn hold(&self, owner: Owner, next: Option<(u8, f64)>, window: &mut Window, cx: &mut App) {
        let note = next.map(|(note, _)| note);
        let (before, after, on_note_off) = self.hands.update(cx, |hands, cx| {
            let before = hands.notes();
            let held = match owner {
                Owner::Pointer => &mut hands.pointer,
                Owner::Key => &mut hands.key,
            };
            if *held != note {
                *held = note;
                cx.notify();
            }
            (before, hands.notes(), hands.on_note_off.clone())
        });
        for note in before.iter().filter(|note| !after.contains(note)) {
            if let Some(on_note_off) = &on_note_off {
                on_note_off(note, window, cx);
            }
        }
        if let Some((note, velocity)) = next
            && !before.contains(&note)
            && let Some(on_note_on) = &self.on_note_on
        {
            let source = match owner {
                Owner::Pointer => EditSource::Pointer,
                Owner::Key => EditSource::Keyboard,
            };
            on_note_on(
                &PianoNote {
                    note,
                    velocity,
                    source,
                },
                window,
                cx,
            );
        }
    }

    fn release(&self, window: &mut Window, cx: &mut App) {
        self.hold(Owner::Pointer, None, window, cx);
        self.hold(Owner::Key, None, window, cx);
    }
}

/// How hard a key on the computer plays.
const FIRM: f64 = 0.8;

impl Regions for Piano {
    type Reading = PianoReading;

    fn shell(&mut self) -> &mut Shell<PianoReading> {
        &mut self.shell
    }
}

impl RenderOnce for Piano {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            from,
            to,
            disabled,
            ..
        } = self;
        require(
            "Piano",
            from < to && to <= 127,
            "Expected MIDI notes up to 127 with from < to",
        );
        let keys = Keys {
            first: if is_black(from) { from - 1 } else { from },
            last: if is_black(to) { to + 1 } else { to },
            side: expect("Piano", pixels(self.cell, 8.0)),
            height: expect("Piano", pixels(self.height, 24.0)),
        };
        let player = Player::new(&id, self.on_note_on, self.on_note_off, window, cx);
        let held = player.hands.read(cx).notes();
        if disabled && !held.is_empty() {
            let player = player.clone();
            window.defer(cx, move |window, cx| player.release(window, cx));
        }
        let mut notes = self.active;
        notes.extend(held);
        notes.sort_unstable();
        notes.dedup();
        let reading = PianoReading {
            from: keys.first,
            to: keys.last,
            notes,
            disabled,
        };

        // Tab stops once: at the key that had focus last.
        let home = window.use_keyed_state(key(&id, "home"), cx, |_, _| keys.first);
        let last = *home.read(cx);
        let stop = if (keys.first..=keys.last).contains(&last) {
            last
        } else {
            keys.first
        };
        let controls: Vec<(u8, ElementId, Control)> = (keys.first..=keys.last)
            .map(|note| {
                let id = ElementId::from((key(&id, "key"), SharedString::from(note.to_string())));
                let control = Control::new(&id, disabled, window, cx);
                control.tab_stop(note == stop, cx);
                on_blur(&id, &control.focus_handle(cx), window, cx, {
                    let player = player.clone();
                    move |window, cx| {
                        // By now another key may be playing.
                        if player.hands.read(cx).key == Some(note) {
                            player.hold(Owner::Key, None, window, cx);
                        }
                    }
                });
                (note, id, control)
            })
            .collect();
        let handles: Rc<[FocusHandle]> = controls
            .iter()
            .map(|(.., control)| control.focus_handle(cx))
            .collect();

        let sheet = drag_sheet(&id, !disabled, window, cx, {
            let (player, home, handles) = (player.clone(), home.clone(), handles.clone());
            move |drag: &Drag, window: &mut Window, cx: &mut App| {
                let starts = drag.phase == Phase::Start;
                if disabled || matches!(drag.phase, Phase::End | Phase::Lost) {
                    return player.hold(Owner::Pointer, None, window, cx);
                }
                let struck = keys.at(drag.x, drag.y);
                if let Some((note, _)) = struck {
                    home.update(cx, |home, _| *home = note);
                }
                if starts {
                    // Focus goes to the key that was struck.
                    window.prevent_default();
                    if let Some((note, _)) = struck {
                        window.focus(&handles[usize::from(note - keys.first)], cx);
                    }
                }
                let velocity = |depth: f64| ((0.3 + 0.7 * depth) * 100.0).round() / 100.0;
                let struck = struck.map(|(note, depth)| (note, velocity(depth)));
                player.hold(Owner::Pointer, struck, window, cx);
            }
        });
        let hover = (!disabled).then(|| {
            let hands = player.hands.clone();
            let cursor = CursorStyle::PointingHand;
            hover_sheet(&id, cursor, window, cx, move |place, _, cx| {
                let over = place.and_then(|(x, y)| keys.at(x, y));
                let over = over.map(|(note, _)| note);
                if hands.read(cx).hovered != over {
                    hands.update(cx, |hands, cx| {
                        hands.hovered = over;
                        cx.notify();
                    });
                }
            })
        });

        let hands = player.hands.read(cx);
        let hovered = hands
            .hovered
            .filter(|_| !disabled && hands.pointer.is_none());
        let focused = controls
            .iter()
            .find(|(.., control)| control.focus_visible(window))
            .map(|(note, ..)| *note);
        let names = self.om.names;
        let width = keys.whites(keys.last + 1) * keys.side;
        let down = reading.notes.clone();
        let face = drawing(width, keys.height, {
            let theme = theme.clone();
            move |pen, _| {
                for black in [false, true] {
                    let notes = keys.first..=keys.last;
                    for note in notes.filter(|note| is_black(*note) == black) {
                        let (left, width, height) = keys.place(note);
                        let (fill, border) = match (down.contains(&note), black) {
                            (true, _) => (theme.pink, theme.pink),
                            (_, true) => (theme.ink, theme.muted),
                            _ => (theme.paper, theme.paper),
                        };
                        let border = if hovered == Some(note) {
                            theme.blue
                        } else {
                            border
                        };
                        pen.rect(left, 0.0, width, height, fill);
                        pen.outline(left, 0.0, width, height, border);
                        if focused == Some(note) {
                            let (width, height) = (width - 4.0, height - 4.0);
                            pen.outline(left + 2.0, 2.0, width, height, theme.blue);
                        }
                    }
                }
            }
        });

        let on_key_down = |note: u8| {
            let (player, home, handles) = (player.clone(), home.clone(), handles.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if !is_plain(event) {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if matches!(key, "enter" | "space") {
                    if !event.is_held {
                        player.hold(Owner::Key, Some((note, FIRM)), window, cx);
                    }
                } else if let Some(next) = keys.press(key, note) {
                    if next != note {
                        player.hold(Owner::Key, None, window, cx);
                        home.update(cx, |home, cx| {
                            *home = next;
                            cx.notify();
                        });
                        window.focus(&handles[usize::from(next - keys.first)], cx);
                    }
                } else {
                    return;
                }
                cx.stop_propagation();
            }
        };
        let mut buttons = Vec::new();
        for (note, id, control) in controls {
            let (left, width, height) = keys.place(note);
            let caption = match names {
                PianoNames::Naturals if !is_black(note) => Some(letter(note).to_string()),
                PianoNames::Octaves if note.is_multiple_of(12) => Some(name(note)),
                _ => None,
            };
            let caption = caption.map(|caption| {
                let text = f32::from(shape_plain(caption.clone(), &theme, window).width);
                div()
                    .absolute()
                    .top(px(height - 16.0))
                    .left(px(((width - text) / 2.0).floor()))
                    .child(Text::new(caption).tracking(0.0).color(theme.ink))
            });
            let button = div()
                .absolute()
                .top_0()
                .left(px(left))
                .w(px(width))
                .h(px(height))
                .children(caption);
            let button = if disabled {
                // The whole piano is dimmed at once.
                button.id(id)
            } else {
                control.attach(button, cx)
            };
            buttons.push(
                button
                    .role(Role::Button)
                    .aria_label(name(note))
                    .aria_toggled(reading.notes.contains(&note).into())
                    .when(!disabled, |button| {
                        let (released, tapped) = (player.clone(), player.clone());
                        button
                            .on_key_down(on_key_down(note))
                            .on_key_up(move |event, window, cx| {
                                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                    released.hold(Owner::Key, None, window, cx);
                                }
                            })
                            .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                                tapped.hold(Owner::Key, Some((note, FIRM)), window, cx);
                                tapped.hold(Owner::Key, None, window, cx);
                            })
                    }),
            );
        }

        let core = div()
            .id(id)
            .role(Role::Group)
            .aria_label(self.label)
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(keys.height))
            .when(disabled, |piano| piano.opacity(DISABLED_OPACITY))
            .child(face)
            .children(buttons)
            .child(sheet)
            .children(hover);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: Keys = Keys {
        first: 60,
        last: 76,
        side: 20.0,
        height: 72.0,
    };

    #[test]
    fn names_follow_midi() {
        assert_eq!(name(60), "C4");
        assert_eq!(name(0), "C-1");
        assert_eq!(name(127), "G9");
        assert!(is_black(61) && !is_black(64));
    }

    #[test]
    fn keys_sit_on_whole_pixels() {
        assert_eq!(KEYS.place(60), (0.0, 19.0, 72.0));
        assert_eq!(KEYS.place(61), (13.0, 13.0, 43.0));
        assert_eq!(KEYS.place(76), (180.0, 19.0, 72.0));
    }

    #[test]
    fn black_keys_lie_on_top() {
        let note = |x, y| KEYS.at(x, y).map(|(note, _)| note);
        assert_eq!(note(14.0, 10.0), Some(61));
        assert_eq!(note(14.0, 50.0), Some(60));
        // The gap between two white keys, and off the end.
        assert_eq!(note(19.5, 50.0), None);
        assert_eq!(note(5.0, 72.0), None);
    }

    #[test]
    fn arrows_stay_on_the_piano() {
        assert_eq!(KEYS.press("right", 60), Some(61));
        assert_eq!(KEYS.press("left", 60), Some(60));
        assert_eq!(KEYS.press("up", 62), Some(74));
        assert_eq!(KEYS.press("up", 70), Some(70));
        assert_eq!(KEYS.press("end", 70), Some(76));
        assert_eq!(KEYS.press("space", 70), None);
    }
}
