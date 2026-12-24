//! Country codes around the top of a globe, with the chosen country named in the middle.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AccessibleAction, App, Div, ElementId, Entity, InteractiveElement, KeyDownEvent, MouseButton,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::countries::Country;
use crate::internal::control::{Control, Ringed, is_plain};
use crate::internal::pixels::drawing;
use crate::internal::state::{Handler, key};
use crate::internal::text::Text;
use crate::internal::trace::round;
use crate::signals::letter;
use crate::theme::Theme;

/// Letters are 8 pixels apart, and a code needs this much of the rim to itself.
const LETTER: f32 = 8.0;
const ROOM: f32 = 56.0;

/// How far outside the rim the codes are.
const OUT: f64 = 27.0;

/// The size of a code's box, without its letters.
const PADDING: f32 = 7.0;
const HEIGHT: f32 = 23.0;

/// How long typing may pause and still go on with the same name.
const PAUSE: Duration = Duration::from_millis(800);

/// The country at the top of the dial.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Top {
    /// Its place in the list.
    pub(crate) index: usize,
    /// Whether it was chosen. Otherwise it is only the one that the globe faces.
    pub(crate) chosen: bool,
}

/// What the dial on a globe needs to draw and to move.
pub(crate) struct Dial {
    pub(crate) label: String,
    pub(crate) countries: Rc<[&'static Country]>,
    pub(crate) top: Top,
    pub(crate) radius: i32,
    /// The middle of the globe on the stage.
    pub(crate) center: (f32, f32),
    /// The size of the stage.
    pub(crate) stage: (f32, f32),
    /// The room over the plot.
    pub(crate) above: f32,
    /// Draw the dial. Without it the control still works from the keyboard.
    pub(crate) show: bool,
    pub(crate) on_pick: Handler<SharedString>,
}

#[derive(Default)]
struct Typing {
    text: String,
    at: Option<Instant>,
}

/// A code or the chosen name, at a place on the rim.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    offset: i32,
    x: i32,
    drop: i32,
}

/// The degrees between two codes.
fn spacing(radius: i32) -> i32 {
    let angle = f64::from(ROOM) / (f64::from(radius) + OUT);
    (angle.to_degrees().ceil() as i32).max(16)
}

/// The places on the rim, from left to right. A name of `letters` pushes out the neighbors it
/// would run into.
fn slots(radius: i32, count: usize, letters: Option<usize>) -> Vec<Slot> {
    if count == 0 {
        return Vec::new();
    }
    let spacing = spacing(radius);
    let reach = (80 / spacing).min((count as i32 - 1) / 2);
    let middle = letters.map_or(ROOM, |letters| (letters + 4) as f32 * LETTER) / 2.0;
    let far = f64::from(radius) + OUT;
    let places = (-reach..=reach).map(|offset| {
        let (sin, cos) = f64::from(offset * spacing).to_radians().sin_cos();
        Slot {
            offset,
            x: round(far * sin),
            drop: round(far * (1.0 - cos)),
        }
    });
    places
        .filter(|slot| {
            slot.offset == 0 || slot.drop >= 14 || slot.x.abs() as f32 - LETTER * 1.5 >= middle
        })
        .collect()
}

/// Visit the dots of the scale between the globe and the codes. Every fourth mark is longer.
fn ticks(radius: i32, (x, y): (f32, f32), mut visit: impl FnMut(i32, i32, bool)) {
    let spacing = f64::from(spacing(radius));
    let (x, y) = (f64::from(x), f64::from(y));
    let mut angle = -80.0_f64;
    while angle <= 80.0 {
        let turns = angle / spacing;
        let long = (turns - turns.round()).abs() < 1e-6;
        let (sin, cos) = angle.to_radians().sin_cos();
        for dot in 0..if long { 7 } else { 3 } {
            let far = f64::from(radius + 7 + dot);
            visit(round(x + far * sin), round(y - far * cos), long);
        }
        angle += spacing / 4.0;
    }
}

/// The country that typing leads to. One letter moves on to the next match, and more letters
/// narrow the one in hand.
fn find(countries: &[&Country], from: usize, typed: &str) -> Option<usize> {
    let skip = usize::from(typed.chars().count() == 1);
    (from + skip..from + skip + countries.len())
        .map(|index| index % countries.len())
        .find(|index| countries[*index].label.to_lowercase().starts_with(typed))
}

/// Where a key leads, if it is one that moves the dial.
fn press(
    event: &KeyDownEvent,
    countries: &[&Country],
    top: Top,
    typing: &Entity<Typing>,
    cx: &mut App,
) -> Option<usize> {
    let count = countries.len();
    if count == 0 || !is_plain(event) {
        return None;
    }
    let by = |by: i32| (top.index as i32 + by).rem_euclid(count as i32) as usize;
    // The first press takes the country at the top.
    let step = i32::from(top.chosen);
    Some(match event.keystroke.key.as_str() {
        "right" | "up" => by(step),
        "left" | "down" => by(-step),
        "pageup" => by(10),
        "pagedown" => by(-10),
        "home" => 0,
        "end" => count - 1,
        "space" => return None,
        _ => {
            let letter = letter(event)?.to_lowercase();
            let now = cx.background_executor().now();
            let typed = typing.update(cx, |typing, _| {
                let recent = |at| now.duration_since(at) < PAUSE;
                if !typing.at.is_some_and(recent) {
                    typing.text.clear();
                }
                typing.text.push_str(&letter);
                typing.at = Some(now);
                typing.text.clone()
            });
            find(countries, top.index, &typed)?
        }
    })
}

/// The first pixel of something `size` long whose middle is at `middle`.
fn start(middle: f32, size: f32) -> f32 {
    (middle - size / 2.0 + 0.5).floor()
}

impl Dial {
    /// Draw it over the surrounding `relative` stage. `top` tells which country is at the top by
    /// the time a key comes.
    pub(crate) fn render(
        self,
        id: &ElementId,
        top: impl Fn(&App) -> Top + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let theme = Theme::of(cx);
        let control = Control::new(id, false, window, cx);
        let focused = control.focus_visible(window);
        let typing = window.use_keyed_state(key(id, "typing"), cx, |_, _| Typing::default());
        let (width, height) = self.stage;
        let count = self.countries.len();
        let name = self
            .top
            .chosen
            .then(|| self.countries[self.top.index].label);

        let pick = {
            let (countries, on_pick) = (self.countries.clone(), self.on_pick.clone());
            move |index: usize, window: &mut Window, cx: &mut App| {
                on_pick(&countries[index].id.into(), window, cx);
            }
        };
        let top = Rc::new(top);
        let step = |by: i32| {
            let (top, pick) = (top.clone(), pick.clone());
            move |window: &mut Window, cx: &mut App| {
                let top = top(cx);
                let by = if top.chosen { by } else { 0 };
                if count > 0 {
                    let next = (top.index as i32 + by).rem_euclid(count as i32);
                    pick(next as usize, window, cx);
                }
            }
        };
        let (more, less) = (step(1), step(-1));
        let on_key_down = {
            let (countries, pick, top) = (self.countries.clone(), pick.clone(), top.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let top = top(cx);
                if let Some(next) = press(event, &countries, top, &typing, cx) {
                    pick(next, window, cx);
                    cx.stop_propagation();
                }
            }
        };
        // The control lies beside the globe, where it leaves the pointer to what is on the globe.
        // Only the codes take a press, and hand it the focus.
        let strip = div()
            .absolute()
            .top_0()
            .left_0()
            .w(px(width))
            .h(px(self.above));
        let slider = control
            .attach(strip, cx)
            .cursor_default()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .role(Role::Slider)
            .aria_label(self.label)
            .aria_value(name.unwrap_or("None"))
            .aria_numeric_value((self.top.index + 1).min(count).max(1) as f64)
            .aria_min_numeric_value(1.0)
            .aria_max_numeric_value(count.max(1) as f64)
            .on_key_down(on_key_down)
            .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                more(window, cx);
            })
            .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                less(window, cx);
            });
        let dial = div().absolute().inset_0().child(slider);
        if !self.show || count == 0 {
            return dial.ringed(focused, theme.blue);
        }

        let (radius, center) = (self.radius, self.center);
        let (line, muted) = (theme.line, theme.muted);
        let scale = drawing(width, height, move |pen, _| {
            ticks(radius, center, |x, y, long| {
                pen.rect(
                    x as f32,
                    y as f32,
                    1.0,
                    1.0,
                    if long { muted } else { line },
                );
            });
        });
        let focus = control.focus_handle(cx);
        let slots = slots(radius, count, name.map(|name| name.chars().count()));
        let slots = slots.into_iter().map(|Slot { offset, x, drop }| {
            let index = (self.top.index as i32 + offset).rem_euclid(count as i32) as usize;
            let country = self.countries[index];
            let named = offset == 0 && self.top.chosen;
            let text = if named {
                country.label.to_uppercase()
            } else {
                country.id.to_string()
            };
            let letters = text.chars().count() + if named { 4 } else { 0 };
            let bracket = if focused { theme.blue } else { theme.pink };
            let bracket = move |text: &'static str| named.then(|| Text::new(text).color(bracket));
            let (focus, pick) = (focus.clone(), pick.clone());
            div()
                .id((key(id, "slot"), SharedString::from(country.id)))
                .absolute()
                .left(px(start(
                    center.0 + x as f32,
                    letters as f32 * LETTER + PADDING,
                )))
                .top(px(start(
                    center.1 - (f64::from(radius) + OUT) as f32 + drop as f32,
                    HEIGHT,
                )))
                .flex()
                .py(px(5.0))
                .pl(px(4.0))
                .pr(px(3.0))
                .text_color(if named { theme.paper } else { theme.muted })
                .hover(|slot| slot.text_color(theme.paper))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.focus(&focus, cx);
                    window.prevent_default();
                })
                .on_click(move |_, window, cx| pick(index, window, cx))
                .children(bracket("[ "))
                .child(Text::new(text))
                .children(bracket(" ]"))
        });
        dial.child(
            div()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .child(scale.absolute().inset_0()),
        )
        .children(slots)
        .ringed(focused, theme.blue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::countries::COUNTRIES;

    #[test]
    fn a_long_name_pushes_its_neighbors_out() {
        let offsets = |letters| {
            let slots = slots(178, 236, letters);
            slots.iter().map(|slot| slot.offset).collect::<Vec<_>>()
        };
        assert_eq!(offsets(None), [-5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5]);
        assert_eq!(offsets(Some(35)), [-5, -4, -3, -2, 0, 2, 3, 4, 5]);
        // A short list is on the dial only once.
        assert_eq!(slots(178, 2, None).len(), 1);
        assert!(slots(178, 0, None).is_empty());
    }

    #[test]
    fn typing_goes_on_with_one_letter_and_narrows_with_more() {
        let list: Vec<&Country> = ["BRA", "ESP", "EGY", "SGP", "JPN"]
            .iter()
            .filter_map(|id| COUNTRIES.iter().find(|country| country.id == *id))
            .collect();
        assert_eq!(find(&list, 0, "s"), Some(1));
        assert_eq!(find(&list, 1, "s"), Some(3));
        assert_eq!(find(&list, 3, "sp"), Some(1));
        assert_eq!(find(&list, 0, "x"), None);
    }
}
