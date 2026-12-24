//! What surrounds the component in a specimen: the choices, and the switches for its parts.

use gpui::{
    App, AppContext, Context, Div, ElementId, Entity, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use totemui::{
    Button, Clock, Dropdown, DropdownOption, Fps, Label, OptionRow, Selector, SelectorOption,
    Switch, SwitchOm, Tone, prelude::*,
};

use crate::app::{Route, link};
use crate::shared::Shared;
use crate::views::View;

/// The column a specimen stacks its rows in.
pub fn stack() -> Div {
    div().flex().flex_col().items_start().gap(px(6.0)).w_full()
}

/// Set a signal apart from the switches above it.
pub fn specimen(component: impl IntoElement) -> impl IntoElement {
    div().mt(px(6.0)).child(component)
}

/// A line of muted text below a component.
pub fn status(text: impl Into<SharedString>) -> impl IntoElement {
    Label::new(text).tone(Tone::Muted).tracking(1.0)
}

/// A sentence or two of muted text, as wide as a specimen.
pub fn note(text: &'static str) -> impl IntoElement {
    prose(text, 252.0)
}

/// A paragraph of muted text, wrapped at a width.
pub fn prose(text: &'static str, width: f32) -> impl IntoElement {
    let words = text.split(' ').map(status);
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(8.0))
        .max_w(px(width))
        .children(words)
}

/// Leads to the page that shows more of what a helper does.
pub fn open_trial(shared: &Entity<Shared>, cx: &App) -> impl IntoElement + use<> {
    let (shared, title) = (shared.clone(), "Open parallax trial");
    link("trial", title, cx)
        .on_click(move |_, _, cx| {
            shared.update(cx, |_, cx| cx.emit(Route::View(View::Parallax)));
        })
        .child(Label::new(title).tone(Tone::Blue).tracking(1.0))
}

/// Pick one of a few named values.
pub fn choices<T: Named>(
    axis: &'static str,
    value: T,
    on_change: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let options: Vec<SelectorOption> = T::ALL
        .iter()
        .map(|value| SelectorOption::new(value.name(), value.name()))
        .collect();
    div().w_full().child(
        Selector::new(ElementId::Name(axis.into()), axis, value.name(), options)
            .wrap()
            .on_change(move |id, window, cx| {
                if let Some(value) = T::ALL.iter().find(|value| value.name() == id.as_ref()) {
                    on_change(value, window, cx);
                }
            }),
    )
}

/// A value with a name on screen.
pub trait Named: Copy + 'static {
    const ALL: &'static [Self];

    fn name(self) -> &'static str;
}

/// Name the values of an enum: `named!(Plot { Line, Stepped })`.
macro_rules! named {
    ($type:ty { $($value:ident $(= $name:literal)?),+ $(,)? }) => {
        impl $crate::chrome::Named for $type {
            const ALL: &'static [Self] = &[$(Self::$value),+];

            fn name(self) -> &'static str {
                #[allow(unreachable_patterns)]
                match self {
                    $(Self::$value => $crate::chrome::named!(@ $value $($name)?),)+
                }
            }
        }
    };
    (@ $value:ident $name:literal) => { $name };
    (@ $value:ident) => { stringify!($value) };
}
pub(crate) use named;

/// A switch with its name in front of it.
pub fn setting(
    id: &'static str,
    label: &'static str,
    checked: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Switch {
    Switch::new(id, label, checked)
        .on_change(on_change)
        .leading(|reading, _, _| status(reading.label.clone()))
}

/// Picks how often what moves on screen is drawn.
pub fn motion_picker(id: &'static str, label: &'static str, clock: &Clock, cx: &App) -> Dropdown {
    let clock = clock.clone();
    let rate = |fps: Fps| SharedString::from(fps.hz().to_string());
    let rates = Fps::CHOICES.map(|fps| DropdownOption::new(rate(fps), format!("{} FPS", fps.hz())));
    Dropdown::new(id, label, rate(clock.fps(cx)), rates)
        .flat(true)
        .on_change(move |id: &SharedString, _, cx| {
            let chosen = Fps::CHOICES.into_iter().find(|fps| rate(*fps) == *id);
            if let Some(fps) = chosen {
                clock.set_fps(fps, cx);
            }
        })
}

/// The switches for a component's optional parts, and for disabling it.
///
/// It is a view of its own. A specimen reads it while rendering, and so follows it.
pub struct Menu {
    disabled: Option<bool>,
    parts: Vec<(&'static str, bool)>,
    expanded: bool,
}

impl Menu {
    /// For a signal. Every part starts off.
    pub fn signal(parts: &[&'static str], shared: &Entity<Shared>, cx: &mut App) -> Entity<Self> {
        Self::build(Some(false), parts, shared, cx)
    }

    /// For a readout, which cannot be disabled. Every part starts off.
    pub fn readout(parts: &[&'static str], shared: &Entity<Shared>, cx: &mut App) -> Entity<Self> {
        Self::build(None, parts, shared, cx)
    }

    fn build(
        disabled: Option<bool>,
        parts: &[&'static str],
        shared: &Entity<Shared>,
        cx: &mut App,
    ) -> Entity<Self> {
        let on = shared.read(cx).maximal;
        cx.new(|_| Self {
            disabled,
            parts: parts.iter().map(|&part| (part, on)).collect(),
            expanded: false,
        })
    }

    pub fn disabled(&self) -> bool {
        self.disabled.unwrap_or_default()
    }

    /// Whether a part is on.
    pub fn on(&self, name: &str) -> bool {
        self.parts.iter().any(|&(part, on)| part == name && on)
    }

    /// Turn every part off.
    pub fn turn_off(&mut self, cx: &mut Context<Self>) {
        for (_, on) in &mut self.parts {
            *on = false;
        }
        cx.notify();
    }
}

/// Start a menu with some of its parts on.
pub trait StartsWith {
    fn starts_with(self, parts: &[&str], cx: &mut App) -> Self;
}

impl StartsWith for Entity<Menu> {
    fn starts_with(self, parts: &[&str], cx: &mut App) -> Self {
        self.update(cx, |menu, _| {
            for (part, on) in &mut menu.parts {
                *on |= parts.contains(part);
            }
        });
        self
    }
}

impl Render for Menu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toggle = if self.expanded { "OM −" } else { "OM +" };
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.0))
            .w_full()
            .when_some(self.disabled, |menu, disabled| {
                let change = cx.listener(|menu, disabled: &bool, _, cx| {
                    menu.disabled = Some(*disabled);
                    cx.notify();
                });
                let switch = setting("disabled", "DISABLED", disabled, change);
                menu.child(switch.om(SwitchOm::new().state(true)))
            })
            .when(!self.parts.is_empty(), |menu| {
                let expand = cx.listener(|menu: &mut Self, _, _, cx| {
                    menu.expanded = !menu.expanded;
                    cx.notify();
                });
                menu.child(Button::new("expand", toggle).on_click(expand))
            })
            .when(self.expanded, |menu| {
                let rows = self.parts.iter().enumerate().map(|(index, &(part, on))| {
                    OptionRow::new(part, part.to_uppercase(), on)
                        .width(160.0)
                        .on_change(cx.listener(move |menu, on: &bool, _, cx| {
                            menu.parts[index].1 = *on;
                            cx.notify();
                        }))
                });
                menu.child(div().flex().flex_wrap().gap_x(px(8.0)).children(rows))
            })
    }
}

named!(totemui::Tone {
    Paper,
    Muted,
    Blue,
    Green,
    Red,
    Pink
});
named!(totemui::Face {
    Blue,
    Green,
    Red,
    Pink
});
named!(totemui::Orientation {
    Horizontal,
    Vertical
});
named!(totemui::Treatment {
    Inverse,
    Plain,
    Accent
});
