use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AccessibleAction, Anchor, AnyElement, App, Bounds, Div, ElementId, Entity, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, RenderOnce,
    Role, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
    anchored, canvas, deferred, div, point, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, is_plain};
use crate::internal::editor::TYPING;
use crate::internal::frame::{LINE_HEIGHT, Regions, Shell};
use crate::internal::part::Part;
use crate::internal::pixels::drawing;
use crate::internal::state::{Bindable, Handler, key};
use crate::internal::text::Text;
use crate::readouts::Label;
use crate::theme::Theme;
use crate::types::Tone;
use crate::{FocusNext, FocusPrevious};

/// One option of a [`Dropdown`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropdownOption {
    /// What the dropdown's value is when this is picked. Unique within a dropdown.
    pub id: SharedString,
    /// The text on the option.
    pub label: SharedString,
    /// Whether it cannot be picked.
    pub disabled: bool,
}

impl DropdownOption {
    /// An option that says `label`.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            disabled: false,
        }
    }

    /// Keep it from being picked.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// What a [`Dropdown`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropdownReading {
    /// What it sets.
    pub label: SharedString,
    /// The id of the picked option.
    pub value: SharedString,
    /// The picked option, unless the value fits none.
    pub selected: Option<DropdownOption>,
    /// Every option.
    pub options: Rc<[DropdownOption]>,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`Dropdown`]. All are off by default.
#[derive(Default)]
pub struct DropdownOm {
    label: Part<DropdownReading, Label>,
}

impl DropdownOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the label above the field.
    pub fn label(mut self, label: impl Into<Part<DropdownReading, Label>>) -> Self {
        self.label = label.into();
        self
    }
}

/// One choice out of a list that opens on demand.
///
/// Enter, Space, Up or Down opens the list, and so does the pointer. In it the arrow keys, Home
/// and End move along the options, Enter or Space picks one, and Escape closes it. Typing finds an
/// option by the start of its label, and picks it if the list is closed.
///
/// ```
/// use totemui::{Dropdown, DropdownOm, DropdownOption};
///
/// let rate = Dropdown::new("rate", "RATE", "48", [
///     DropdownOption::new("44.1", "44.1 KHZ"),
///     DropdownOption::new("48", "48 KHZ"),
/// ])
/// .on_change(|rate, _, _| println!("{rate}"))
/// .om(DropdownOm::new().label(true));
/// ```
#[derive(IntoElement)]
pub struct Dropdown {
    id: ElementId,
    label: SharedString,
    value: SharedString,
    options: Rc<[DropdownOption]>,
    on_change: Option<Handler<SharedString>>,
    disabled: bool,
    flat: bool,
    om: DropdownOm,
    shell: Shell<DropdownReading>,
}

impl Dropdown {
    /// A dropdown for `label`, on the option whose id is `value`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        options: impl Into<Rc<[DropdownOption]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            options: options.into(),
            on_change: None,
            disabled: false,
            flat: false,
            om: DropdownOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `value`.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Leave out the box, so that it reads as text beside other text.
    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: DropdownOm) -> Self {
        self.om = om;
        self
    }
}

/// How long someone may pause while typing the start of a label.
const PAUSE: Duration = Duration::from_secs(1);

/// What a dropdown remembers.
#[derive(Default)]
struct Memory {
    open: bool,
    /// Where the field is.
    field: Bounds<Pixels>,
    scroll: ScrollHandle,
    /// Whether the pointer has been on the open list. Releasing the click that opened it picks
    /// nothing.
    pointed: bool,
    typed: String,
    typed_at: Option<Instant>,
}

/// An option that can be picked.
struct Stop {
    /// Its place among all options.
    place: usize,
    id: SharedString,
    /// The label in lower case.
    label: String,
    focus: FocusHandle,
}

/// The option that typing leads to, starting from the one at `from`.
fn find(labels: &[&str], from: Option<usize>, typed: &str) -> Option<usize> {
    let first = typed.chars().next()?;
    // The same letter over and over goes through the options that start with it.
    let (typed, skip) = if typed.chars().all(|letter| letter == first) {
        (&typed[..first.len_utf8()], 1)
    } else {
        (typed, 0)
    };
    let start = from.map_or_default(|from| from + skip);
    (0..labels.len())
        .map(|step| (start + step) % labels.len())
        .find(|index| labels[*index].starts_with(typed))
}

/// Everything the listeners need.
#[derive(Clone)]
struct Picker {
    memory: Entity<Memory>,
    value: Bindable<SharedString>,
    stops: Rc<[Stop]>,
    field: FocusHandle,
    list: FocusHandle,
}

impl Picker {
    fn selected(&self, cx: &App) -> Option<usize> {
        let value = self.value.get(cx);
        self.stops.iter().position(|stop| stop.id == value)
    }

    fn focused(&self, window: &Window) -> Option<usize> {
        let mut stops = self.stops.iter();
        stops.position(|stop| stop.focus.is_focused(window))
    }

    fn open(&self, window: &mut Window, cx: &mut App) {
        self.memory.update(cx, |memory, cx| {
            memory.open = true;
            memory.pointed = false;
            memory.typed.clear();
            cx.notify();
        });
        self.go(self.selected(cx).unwrap_or(0), window, cx);
    }

    /// Close the list, and put focus back where it came from.
    fn close(&self, window: &mut Window, cx: &mut App) {
        self.memory.update(cx, |memory, cx| {
            memory.open = false;
            memory.typed.clear();
            cx.notify();
        });
        window.focus(&self.field, cx);
    }

    fn go(&self, index: usize, window: &mut Window, cx: &mut App) {
        let Some(stop) = self.stops.get(index) else {
            return window.focus(&self.list, cx);
        };
        window.focus(&stop.focus, cx);
        self.memory.read(cx).scroll.scroll_to_item(stop.place);
    }

    fn pick(&self, index: usize, window: &mut Window, cx: &mut App) {
        self.close(window, cx);
        if let Some(stop) = self.stops.get(index) {
            self.value.set(stop.id.clone(), window, cx);
        }
    }

    /// Whether the last letter is recent enough for a space to belong to the label.
    fn is_typing(&self, cx: &App) -> bool {
        let memory = self.memory.read(cx);
        let recent = memory.typed_at.is_some_and(|at| at.elapsed() < PAUSE);
        recent && !memory.typed.is_empty()
    }

    /// The option that a typed letter leads to.
    fn find(&self, letter: &str, from: Option<usize>, cx: &mut App) -> Option<usize> {
        let going_on = self.is_typing(cx);
        let typed = self.memory.update(cx, |memory, _| {
            if !going_on {
                memory.typed.clear();
            }
            memory.typed.push_str(&letter.to_lowercase());
            memory.typed_at = Some(Instant::now());
            memory.typed.clone()
        });
        let labels: Vec<&str> = self.stops.iter().map(|stop| stop.label.as_str()).collect();
        find(&labels, from, &typed)
    }

    /// A key while the list is closed.
    fn press_field(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        let arrow = matches!(stroke.key.as_str(), "up" | "down");
        // Alt and an arrow is how a list opens on Windows.
        if !is_plain(event) && !(arrow && stroke.modifiers.alt) {
            return;
        }
        if stroke.key == "space" && self.is_typing(cx) {
            self.find(" ", self.selected(cx), cx);
        } else if arrow || matches!(stroke.key.as_str(), "enter" | "space") {
            self.open(window, cx);
        } else if let Some(letter) = letter(event) {
            if let Some(index) = self.find(letter, self.selected(cx), cx) {
                self.value.set(self.stops[index].id.clone(), window, cx);
            }
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// A key while the list is open.
    fn press_list(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        if !is_plain(event) {
            return;
        }
        let at = self.focused(window);
        let last = self.stops.len().saturating_sub(1);
        match stroke.key.as_str() {
            "escape" => self.close(window, cx),
            "down" => self.go(at.map_or_default(|at| (at + 1).min(last)), window, cx),
            "up" => self.go(at.map_or_default(|at| at.saturating_sub(1)), window, cx),
            "home" | "pageup" => self.go(0, window, cx),
            "end" | "pagedown" => self.go(last, window, cx),
            "space" if self.is_typing(cx) => {
                if let Some(index) = self.find(" ", at, cx) {
                    self.go(index, window, cx);
                }
            }
            "enter" | "space" => {
                if let Some(at) = at {
                    self.pick(at, window, cx);
                }
            }
            _ => {
                let Some(letter) = letter(event) else {
                    return;
                };
                if let Some(index) = self.find(letter, at, cx) {
                    self.go(index, window, cx);
                }
            }
        }
        cx.stop_propagation();
    }
}

/// What a key types, if it is one letter.
pub(crate) fn letter(event: &KeyDownEvent) -> Option<&str> {
    let stroke = &event.keystroke;
    let typed = stroke.key_char.as_deref().unwrap_or(&stroke.key);
    let is_letter = typed.chars().count() == 1 && !typed.contains(char::is_control);
    is_letter.then_some(typed)
}

impl Regions for Dropdown {
    type Reading = DropdownReading;

    fn shell(&mut self) -> &mut Shell<DropdownReading> {
        &mut self.shell
    }
}

/// The closed control: the picked option, and an arrow made of five rows.
fn render_field(
    selected: Option<&DropdownOption>,
    flat: bool,
    control: &Control,
    memory: &Entity<Memory>,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::of(cx);
    let (edge, fill) = if control.focus_visible(window) {
        (theme.blue, theme.ink)
    } else if control.hovered() {
        (theme.muted, theme.panel)
    } else {
        (theme.line, theme.ink)
    };
    let blue = theme.blue;
    let arrow = drawing(9.0, 5.0, move |pen, _| {
        for row in 0..5 {
            let row = row as f32;
            pen.rect(row, row, 9.0 - 2.0 * row, 1.0, blue);
        }
    });
    let text = selected.map_or_else(SharedString::default, |option| option.label.clone());
    let memory = memory.clone();
    let measure = canvas(
        move |bounds, _, cx| memory.update(cx, |memory, _| memory.field = bounds),
        |_, (), _, _| (),
    );
    let text = Text::new(text).truncate();
    let field = div().relative().flex().items_center().max_w_full();
    let field = if flat {
        let color = if control.hovered() {
            theme.paper
        } else {
            theme.blue
        };
        field
            .h(px(13.0))
            .pr(px(14.0))
            .child(div().flex().min_w_0().child(text.color(color)))
            .child(arrow.absolute().right_0().top(px(4.0)))
            .child(measure.absolute().inset_0())
            .when(control.focus_visible(window), |field| {
                let ring = div().absolute().inset(px(-3.0));
                field.child(ring.border(px(1.0)).border_color(theme.blue))
            })
    } else {
        field
            .h(px(27.0))
            .pl(px(8.0))
            .pr(px(27.0))
            .border(px(1.0))
            .border_color(edge)
            .bg(fill)
            .child(div().flex().min_w_0().child(text.lowered()))
            .child(arrow.absolute().right(px(8.0)).top(px(10.0)))
            // The border is outside the box that this fills.
            .child(measure.absolute().inset(px(-1.0)))
    };
    control.attach(field, cx)
}

fn render_option(
    option: &DropdownOption,
    checked: bool,
    control: &Control,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::of(cx);
    let current = control.hovered() || control.focus_visible(window);
    let text = match (current, checked) {
        (true, _) => theme.ink,
        (_, true) => theme.paper,
        _ => theme.muted,
    };
    let mark = div()
        .flex_none()
        .size(px(4.0))
        .when(checked, |mark| mark.bg(theme.pink));
    let row = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .px(px(8.0))
        .pt(px(5.0))
        .pb(px(4.0))
        .when(current, |row| row.bg(theme.blue))
        .child(mark)
        .child(Text::new(option.label.clone()).color(text));
    control
        .attach(row, cx)
        .role(Role::ListBoxOption)
        .aria_label(option.label.clone())
        .aria_selected(checked)
}

impl RenderOnce for Dropdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx).clone();
        let Self {
            id,
            options,
            disabled,
            ..
        } = self;
        let value = Bindable::new(&id, self.value, self.on_change, window, cx);
        let current = value.get(cx);
        let selected = options.iter().find(|option| option.id == current).cloned();
        let memory = window.use_keyed_state(key(&id, "memory"), cx, |_, _| Memory::default());
        let control = Control::new(&id, disabled, window, cx);
        let list = Control::new(&key(&id, "list"), disabled, window, cx);
        list.tab_stop(false, cx);
        let controls: Vec<Control> = options
            .iter()
            .map(|option| {
                let id = (key(&id, "option"), option.id.clone()).into();
                let control = Control::new(&id, disabled || option.disabled, window, cx);
                control.tab_stop(false, cx);
                control
            })
            .collect();
        let picker = Picker {
            memory: memory.clone(),
            value,
            stops: options
                .iter()
                .zip(&controls)
                .enumerate()
                .filter(|(_, (option, _))| !option.disabled)
                .map(|(place, (option, control))| Stop {
                    place,
                    id: option.id.clone(),
                    label: option.label.to_lowercase(),
                    focus: control.focus_handle(cx),
                })
                .collect(),
            field: control.focus_handle(cx),
            list: list.focus_handle(cx),
        };
        // The list closes once focus is anywhere else.
        let has_focus = picker.focused(window).is_some() || picker.list.is_focused(window);
        let open = !disabled && has_focus && memory.read(cx).open;
        if !open {
            memory.update(cx, |memory, _| memory.open = false);
        }

        let text = self.label.clone();
        let field = render_field(selected.as_ref(), self.flat, &control, &memory, window, cx)
            .role(Role::ComboBox)
            .aria_label(self.label.clone())
            .aria_expanded(open)
            .when_some(selected.clone(), |field, option| {
                field.aria_value(option.label)
            })
            .when(!disabled, |field| {
                let (press, click, act) = (picker.clone(), picker.clone(), picker.clone());
                field
                    // It takes everything that is typed, as a native one does.
                    .key_context(TYPING)
                    .on_key_down(move |event, window, cx| press.press_field(event, window, cx))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        // Focus goes to the list, or back to where it was.
                        window.prevent_default();
                        if open {
                            click.close(window, cx);
                        } else {
                            click.open(window, cx);
                        }
                    })
                    .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                        if open {
                            act.close(window, cx);
                        } else {
                            act.open(window, cx);
                        }
                    })
            });

        let popup = open.then(|| -> AnyElement {
            let bounds = memory.read(cx).field;
            let scroll = memory.read(cx).scroll.clone();
            // As tall as the larger of the spaces above and below it.
            let room = window.viewport_size().height - bounds.bottom();
            let room = room.max(bounds.top()) - px(2.0);
            let rows = options.iter().zip(&controls).map(|(option, control)| {
                let row = render_option(option, option.id == current, control, window, cx);
                let mut stops = picker.stops.iter();
                let Some(index) = stops.position(|stop| stop.id == option.id) else {
                    return row.aria_description("Unavailable");
                };
                let (hover, down) = (picker.clone(), picker.clone());
                let (pick, act) = (picker.clone(), picker.clone());
                row.on_mouse_move(move |_, window, cx| {
                    hover.memory.update(cx, |memory, _| memory.pointed = true);
                    let focus = &hover.stops[index].focus;
                    if !focus.is_focused(window) {
                        window.focus(focus, cx);
                    }
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    down.memory.update(cx, |memory, _| memory.pointed = true);
                })
                .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                    if pick.memory.read(cx).pointed {
                        pick.pick(index, window, cx);
                    }
                })
                .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                    act.pick(index, window, cx);
                })
            });
            let rows: Vec<_> = rows.collect();
            let (press, outside) = (picker.clone(), picker.clone());
            let (next, previous) = (picker.clone(), picker.clone());
            let list = div()
                .id(key(&id, "list"))
                .role(Role::ListBox)
                .aria_label(self.label.clone())
                .track_focus(&picker.list)
                .key_context(TYPING)
                .occlude()
                .flex()
                .flex_col()
                .min_w(bounds.size.width)
                .max_h(room)
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .p(px(1.0))
                .border(px(1.0))
                .border_color(theme.line)
                .bg(theme.ink)
                // A deferred element is painted without the line height of the frame.
                .line_height(px(LINE_HEIGHT))
                .on_key_down(move |event, window, cx| press.press_list(event, window, cx))
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .on_mouse_down_out(move |event, window, cx| {
                    // The field closes the list itself.
                    if !outside.memory.read(cx).field.contains(&event.position) {
                        outside.close(window, cx);
                    }
                })
                // Tab goes on from the field.
                .on_action(move |_: &FocusNext, window, cx| {
                    next.close(window, cx);
                    cx.propagate();
                })
                .on_action(move |_: &FocusPrevious, window, cx| {
                    previous.close(window, cx);
                    cx.propagate();
                })
                .children(rows);
            let place = anchored()
                .attach(bounds, Anchor::BottomLeft)
                .offset(point(px(0.0), px(2.0)))
                .snap_to_window()
                .child(list);
            deferred(place).with_priority(1).into_any_element()
        });

        let reading = DropdownReading {
            label: self.label,
            value: current,
            selected,
            options,
            disabled,
        };
        let label = self.om.label.render_with(
            &reading,
            || Label::new(text),
            |label| label.tone_or(Tone::Muted),
            window,
            cx,
        );
        // Like a label in a browser, it puts focus in the field it names.
        let label = label.map(|label| {
            div().flex().child(label).when(!disabled, |label| {
                let focus = picker.field.clone();
                label.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.focus(&focus, cx);
                    window.prevent_default();
                })
            })
        });
        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .max_w_full()
            .gap(px(6.0))
            .children(label)
            .child(field)
            .children(popup);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_finds_a_label_by_its_start() {
        let labels = ["44.1 khz", "48 khz", "88.2 khz", "96 khz"];
        assert_eq!(find(&labels, Some(3), "4"), Some(0));
        assert_eq!(find(&labels, Some(0), "4"), Some(1));
        // One letter after another narrows it down.
        assert_eq!(find(&labels, Some(0), "48"), Some(1));
        // The same one again goes on to the next.
        assert_eq!(find(&labels, Some(0), "44"), Some(1));
        assert_eq!(find(&labels, Some(1), "x"), None);
        assert_eq!(find(&[], None, "x"), None);
    }
}
