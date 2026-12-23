//! Shortcuts for a window, or for one part of it.

use std::rc::Rc;
use std::str::FromStr;

use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    Keystroke, Modifiers, ParentElement, RenderOnce, StyleRefinement, Styled, Subscription, Window,
    div, prelude::FluentBuilder,
};

use crate::internal::editor::is_typing;
use crate::internal::state::key;
use crate::types::RangeError;

/// A key with modifiers: `K`, `Shift+K`, `Mod+S`, `Space`, `Up`, or `Shift+Digit3`.
///
/// `Mod` is ⌘ on Apple devices and Ctrl elsewhere. `Digit3` and `KeyW` name a place on the board.
/// GPUI reports keys and not places, so these assume a US layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    key: String,
    physical: bool,
    primary: bool,
    modifiers: Modifiers,
}

/// What Shift turns the digits into on a US keyboard.
const SHIFTED_DIGITS: [&str; 10] = [")", "!", "@", "#", "$", "%", "^", "&", "*", "("];

impl FromStr for Chord {
    type Err = RangeError;

    fn from_str(chord: &str) -> Result<Self, RangeError> {
        let mut parts: Vec<String> = chord
            .split('+')
            .map(|part| part.trim().to_lowercase())
            .collect();
        let last = parts.pop().unwrap_or_default();
        let mut modifiers = Modifiers::none();
        let mut primary = false;
        for part in &parts {
            match part.as_str() {
                "ctrl" => modifiers.control = true,
                "meta" => modifiers.platform = true,
                "alt" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                "mod" => primary = true,
                _ => return Err(RangeError::new("Unknown modifier in a chord")),
            }
        }
        let place = last
            .strip_prefix("digit")
            .or_else(|| last.strip_prefix("key"))
            .filter(|place| place.len() == 1);
        let name = match last.as_str() {
            "" => return Err(RangeError::new("A chord needs a key")),
            "esc" => "escape",
            "plus" => "+",
            "arrowup" => "up",
            "arrowdown" => "down",
            "arrowleft" => "left",
            "arrowright" => "right",
            other => place.unwrap_or(other),
        };
        Ok(Self {
            key: name.to_string(),
            physical: place.is_some(),
            primary,
            modifiers,
        })
    }
}

impl Chord {
    fn matches(&self, stroke: &Keystroke, cx: &App) -> bool {
        let shifted_digit = self
            .key
            .parse::<usize>()
            .ok()
            .filter(|_| self.physical)
            .and_then(|digit| SHIFTED_DIGITS.get(digit))
            .is_some_and(|symbol| *symbol == stroke.key);
        if stroke.key != self.key && !shifted_digit {
            return false;
        }
        let apple = Modifiers::command().secondary(cx);
        let wanted = Modifiers {
            control: self.modifiers.control || (self.primary && !apple),
            platform: self.modifiers.platform || (self.primary && apple),
            ..self.modifiers
        };
        // `?` and `+` already say that Shift is down on the layouts that need it.
        let symbol = !self.physical
            && self.key.chars().count() == 1
            && !self.key.chars().all(char::is_alphanumeric);
        let shift = stroke.modifiers.shift || shifted_digit;
        stroke.modifiers.control == wanted.control
            && stroke.modifiers.platform == wanted.platform
            && stroke.modifiers.alt == wanted.alt
            && (shift == wanted.shift || symbol)
    }
}

type Action = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

/// Runs actions from the keyboard while focus is inside it.
///
/// Wrap it around the part of a window its shortcuts belong to. Around a whole window, add
/// [`Bindings::whole_window`], so that the keys work before anything has been focused.
///
/// A focused control keeps the plain keys it uses itself: a button keeps Enter and Space, a fader
/// its arrows, and a field everything you can type. Holding a key runs its action once.
///
/// ```
/// use gpui::{ParentElement, Styled};
/// use totemui::{Bindings, Label};
///
/// let app = Bindings::new("app")
///     .whole_window()
///     .size_full()
///     .on("Mod+S", |_, _, _| println!("saved"))
///     .on("Space", |_, _, _| println!("playing"))
///     .child(Label::new("PRESS SPACE"));
/// ```
#[derive(IntoElement)]
pub struct Bindings {
    id: ElementId,
    shortcuts: Vec<(Chord, Action)>,
    whole_window: bool,
    base: Div,
}

impl Bindings {
    /// A scope without shortcuts.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            shortcuts: Vec::new(),
            whole_window: false,
            base: div(),
        }
    }

    /// Run `action` when `chord` goes down. The first shortcut that fits a key wins.
    ///
    /// # Panics
    ///
    /// If `chord` names no key, or has a modifier other than `Ctrl`, `Meta`, `Alt`, `Shift` and
    /// `Mod`. Parse a [`Chord`] yourself to check one that comes from a person.
    #[track_caller]
    pub fn on(
        self,
        chord: &str,
        action: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        match chord.parse() {
            Ok(parsed) => self.on_chord(parsed, action),
            Err(error) => panic!("Bindings: {error}: {chord:?}"),
        }
    }

    /// Run `action` when a parsed `chord` goes down.
    pub fn on_chord(
        mut self,
        chord: Chord,
        action: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.shortcuts.push((chord, Rc::new(action)));
        self
    }

    /// Hold the window's focus whenever nothing else does.
    pub fn whole_window(mut self) -> Self {
        self.whole_window = true;
        self
    }
}

impl Styled for Bindings {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for Bindings {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements);
    }
}

struct Fallback {
    focus: FocusHandle,
    _lost: Subscription,
}

impl RenderOnce for Bindings {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            shortcuts,
            whole_window,
            base,
        } = self;
        let focus = whole_window.then(|| {
            let fallback = window.use_keyed_state(key(&id, "focus"), cx, |window, cx| Fallback {
                focus: cx.focus_handle(),
                _lost: cx.on_focus_lost(window, |fallback: &mut Fallback, window, cx| {
                    window.focus(&fallback.focus, cx);
                }),
            });
            fallback.read(cx).focus.clone()
        });
        if let Some(focus) = &focus
            && window.focused(cx).is_none()
        {
            let focus = focus.clone();
            window.defer(cx, move |window, cx| {
                if window.focused(cx).is_none() {
                    window.focus(&focus, cx);
                }
            });
        }
        base.id(id)
            .when_some(focus, |scope, focus| scope.track_focus(&focus))
            .on_key_down(move |event, window, cx| {
                // ⌘ and Ctrl type nothing, so those reach the shortcuts from a field too.
                let modifiers = event.keystroke.modifiers;
                let typed = !modifiers.platform && !modifiers.control && is_typing(window);
                if event.is_held || typed {
                    return;
                }
                let action = shortcuts
                    .iter()
                    .find(|(chord, _)| chord.matches(&event.keystroke, cx));
                if let Some((_, action)) = action {
                    cx.stop_propagation();
                    action(event, window, cx);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    fn fits(chord: &str, stroke: &'static str, cx: &mut TestAppContext) -> bool {
        let chord: Chord = chord.parse().unwrap();
        let stroke = Keystroke::parse(stroke).unwrap();
        cx.update(|cx| chord.matches(&stroke, cx))
    }

    #[gpui::test]
    fn matches_keys_and_modifiers(cx: &mut TestAppContext) {
        for (chord, stroke) in [
            ("K", "k"),
            ("Shift+K", "shift-k"),
            ("Esc", "escape"),
            ("ArrowUp", "up"),
            ("Ctrl+Alt+Delete", "ctrl-alt-delete"),
            ("?", "shift-?"),
            ("?", "?"),
            ("Shift+Plus", "+"),
            ("KeyW", "w"),
        ] {
            assert!(fits(chord, stroke, cx), "{chord} should take {stroke}");
        }
        for (chord, stroke) in [
            ("K", "shift-k"),
            ("K", "ctrl-k"),
            ("Shift+K", "k"),
            ("3", "#"),
        ] {
            assert!(!fits(chord, stroke, cx), "{chord} should not take {stroke}");
        }
    }

    #[gpui::test]
    fn finds_a_digit_by_its_place(cx: &mut TestAppContext) {
        assert!(fits("Digit3", "3", cx));
        assert!(fits("Shift+Digit3", "shift-3", cx));
        assert!(fits("Shift+Digit3", "#", cx));
        assert!(!fits("Digit3", "#", cx));
    }

    #[gpui::test]
    fn mod_is_the_platform_shortcut_key(cx: &mut TestAppContext) {
        let chord: Chord = "Mod+S".parse().unwrap();
        cx.update(|cx| {
            let secondary = Modifiers::secondary_key(cx);
            let stroke = |modifiers| Keystroke {
                key: "s".into(),
                key_char: None,
                modifiers,
            };
            assert!(chord.matches(&stroke(secondary), cx));
            assert!(!chord.matches(&stroke(Modifiers::none()), cx));
        });
    }

    #[test]
    fn rejects_what_it_cannot_read() {
        assert!("Hyper+K".parse::<Chord>().is_err());
        assert!("Shift+".parse::<Chord>().is_err());
        assert!("".parse::<Chord>().is_err());
    }
}
