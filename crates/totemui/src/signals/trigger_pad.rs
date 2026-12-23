use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AccessibleAction, App, ElementId, Entity, InteractiveElement, IntoElement, KeyDownEvent,
    KeyUpEvent, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, Ringed, is_plain};
use crate::internal::frame::{Readout, Regions, Shell};
use crate::internal::part::Supplied;
use crate::internal::pixels::{Pen, drawing};
use crate::internal::pointer::{Drag, Phase, drag_sheet};
use crate::internal::state::{Handler, key, on_blur};
use crate::internal::text::Text;
use crate::readouts::{Binding, Label, Meter, MeterFill, MeterOm, Treatment, Value, ValueOm};
use crate::theme::Theme;
use crate::types::{EditSource, Tone};

/// What a [`TriggerPad`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggerPadReading {
    /// The text on the pad.
    pub action: SharedString,
    /// Whether it is held down.
    pub active: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// A hit on a [`TriggerPad`], as it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriggerPadHit {
    /// How hard it was, from 0 to 1. `None` if the device does not say, which is the case for keys
    /// and for every pointer GPUI knows of.
    pub pressure: Option<f64>,
    /// What produced it.
    pub source: EditSource,
}

/// The end of a hit on a [`TriggerPad`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriggerPadRelease {
    /// How long the pad was held, in seconds.
    pub held: f64,
    /// Whether something else ended it, such as losing focus or becoming disabled.
    pub cancelled: bool,
}

/// The optional parts of a [`TriggerPad`]. All are off by default.
#[derive(Default)]
pub struct TriggerPadOm {
    binding: Supplied<TriggerPadReading, Binding>,
    pressure: Supplied<TriggerPadReading, f64>,
    hold: Supplied<TriggerPadReading, f64>,
    repeat: Supplied<TriggerPadReading, f64>,
}

impl TriggerPadOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Name the key that does the same.
    pub fn binding(mut self, binding: impl Into<Supplied<TriggerPadReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }

    /// Show how hard the last hit was, from 0 to 1.
    pub fn pressure(mut self, pressure: impl Into<Supplied<TriggerPadReading, f64>>) -> Self {
        self.pressure = pressure.into();
        self
    }

    /// Show how long the last hit was held, in seconds.
    pub fn hold(mut self, hold: impl Into<Supplied<TriggerPadReading, f64>>) -> Self {
        self.hold = hold.into();
        self
    }

    /// Show how often it repeats while held, in hertz.
    pub fn repeat(mut self, repeat: impl Into<Supplied<TriggerPadReading, f64>>) -> Self {
        self.repeat = repeat.into();
        self
    }
}

/// A pad to strike and hold.
///
/// It reports a hit when the pointer or a key goes down, and a release when it comes up again.
/// Enter and Space strike it, and so does its shortcut while it has focus. Losing focus, or
/// becoming disabled, ends a hit early.
///
/// ```
/// use totemui::{TriggerPad, TriggerPadHit, TriggerPadOm};
///
/// let kick = TriggerPad::new("kick", "KICK")
///     .shortcut("K")
///     .on_hit(|hit: &TriggerPadHit, _, _| println!("{:?}", hit.source))
///     .om(TriggerPadOm::new().hold(0.4).repeat(4.0));
/// ```
#[derive(IntoElement)]
pub struct TriggerPad {
    id: ElementId,
    action: SharedString,
    shortcut: Option<SharedString>,
    width: f32,
    disabled: bool,
    on_hit: Option<Handler<TriggerPadHit>>,
    on_release: Option<Handler<TriggerPadRelease>>,
    om: TriggerPadOm,
    shell: Shell<TriggerPadReading>,
}

impl TriggerPad {
    /// A pad that says `action`.
    pub fn new(id: impl Into<ElementId>, action: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            action: action.into(),
            shortcut: None,
            width: SIDE,
            disabled: false,
            on_hit: None,
            on_release: None,
            om: TriggerPadOm::new(),
            shell: Shell::default(),
        }
    }

    /// Another key that strikes the pad while it has focus, such as `K`.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// The width in pixels, for a longer word than the 64 of a square pad have room for.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Run this as a hit lands.
    pub fn on_hit(
        mut self,
        on_hit: impl Fn(&TriggerPadHit, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hit = Some(Rc::new(on_hit));
        self
    }

    /// Run this as a hit ends.
    pub fn on_release(
        mut self,
        on_release: impl Fn(&TriggerPadRelease, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_release = Some(Rc::new(on_release));
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: TriggerPadOm) -> Self {
        self.om = om;
        self
    }
}

/// What is holding the pad down. Only the same thing can let go of it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Owner {
    Pointer,
    /// The key, by name.
    Key(String),
}

struct Hold {
    strike: Option<(Owner, Instant)>,
    /// The handler as of the last render, for when the pad itself goes away.
    on_release: Option<Handler<TriggerPadRelease>>,
    _gone: Subscription,
}

impl Hold {
    /// Let go, and find out what to report.
    fn end(&mut self, cancelled: bool, cx: &App) -> Option<TriggerPadRelease> {
        let (_, start) = self.strike.take()?;
        let held = cx.background_executor().now() - start;
        Some(TriggerPadRelease {
            held: held.as_secs_f64(),
            cancelled,
        })
    }
}

/// Holds the pad down and lets go of it.
#[derive(Clone)]
struct Striker {
    hold: Entity<Hold>,
    on_hit: Option<Handler<TriggerPadHit>>,
}

impl Striker {
    fn new(
        id: &ElementId,
        on_hit: Option<Handler<TriggerPadHit>>,
        on_release: Option<Handler<TriggerPadRelease>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let hold = window.use_keyed_state(key(id, "hold"), cx, |window, cx| Hold {
            strike: None,
            on_release: None,
            _gone: cx.on_release_in(window, |hold: &mut Hold, window, cx| {
                if let Some(release) = hold.end(true, cx)
                    && let Some(on_release) = &hold.on_release
                {
                    on_release(&release, window, cx);
                }
            }),
        });
        hold.update(cx, |hold, _| hold.on_release = on_release);
        Self { hold, on_hit }
    }

    fn owner(&self, cx: &App) -> Option<Owner> {
        let strike = &self.hold.read(cx).strike;
        strike.as_ref().map(|(owner, _)| owner.clone())
    }

    fn hit(&self, owner: Owner, window: &mut Window, cx: &mut App) {
        if self.owner(cx).is_some() {
            return;
        }
        let source = match owner {
            Owner::Pointer => EditSource::Pointer,
            Owner::Key(_) => EditSource::Keyboard,
        };
        let now = cx.background_executor().now();
        self.hold.update(cx, |hold, cx| {
            hold.strike = Some((owner, now));
            cx.notify();
        });
        if let Some(on_hit) = &self.on_hit {
            let pressure = None;
            on_hit(&TriggerPadHit { pressure, source }, window, cx);
        }
    }

    fn release(&self, cancelled: bool, window: &mut Window, cx: &mut App) {
        let (release, on_release) = self.hold.update(cx, |hold, cx| {
            let release = hold.end(cancelled, cx);
            if release.is_some() {
                cx.notify();
            }
            (release, hold.on_release.clone())
        });
        if let Some(release) = release
            && let Some(on_release) = on_release
        {
            on_release(&release, window, cx);
        }
    }
}

/// The side of a pad, and what lies around its face.
const SIDE: f32 = 64.0;
const MARGIN: f32 = 10.0;

/// The corners of a face `width` pixels wide, with arms `arm` pixels long.
fn corners(pen: &mut Pen, width: f32, arm: f32, color: gpui::Hsla) {
    for y in [0.0, 53.0] {
        pen.rect(0.0, y, arm, 1.0, color);
        pen.rect(width - arm, y, arm, 1.0, color);
    }
    for x in [0.0, width - 1.0] {
        pen.rect(x, 1.0, 1.0, arm - 1.0, color);
        pen.rect(x, 54.0 - arm, 1.0, arm - 1.0, color);
    }
}

/// How hard the last hit was, as a bar and in percent.
fn pressure_level(id: &ElementId, pressure: f64) -> impl IntoElement {
    let level = pressure.clamp(0.0, 1.0);
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(4.0))
        .child(Label::new("LAST PRESSURE").tone(Tone::Muted).inside())
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(4.0))
                .child(
                    div().mt(px(2.0)).child(
                        Meter::new(level)
                            .range(0, 1)
                            .fill(MeterFill::Segmented)
                            .om(MeterOm::none())
                            .id(key(id, "pressure"))
                            .aria_label("Last pressure"),
                    ),
                )
                .child(
                    Value::new((level * 100.0).round())
                        .treatment(Treatment::Plain)
                        .om(ValueOm::new().unit("%")),
                ),
        )
}

impl Regions for TriggerPad {
    type Reading = TriggerPadReading;

    fn shell(&mut self) -> &mut Shell<TriggerPadReading> {
        &mut self.shell
    }
}

impl RenderOnce for TriggerPad {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self { id, disabled, .. } = self;
        let control = Control::new(&id, disabled, window, cx);
        let striker = Striker::new(&id, self.on_hit, self.on_release, window, cx);
        if disabled && striker.owner(cx).is_some() {
            let striker = striker.clone();
            window.defer(cx, move |window, cx| striker.release(true, window, cx));
        }
        let active = !disabled && striker.owner(cx).is_some();
        let reading = TriggerPadReading {
            action: self.action,
            active,
            disabled,
        };

        // GPUI also calls this when the window loses focus.
        on_blur(&id, &control.focus_handle(cx), window, cx, {
            let striker = striker.clone();
            move |window, cx| striker.release(true, window, cx)
        });
        let sheet = drag_sheet(&id, !disabled, window, cx, {
            let striker = striker.clone();
            move |drag: &Drag, window: &mut Window, cx: &mut App| {
                let held = striker.owner(cx) == Some(Owner::Pointer);
                match drag.phase {
                    Phase::Start => striker.hit(Owner::Pointer, window, cx),
                    Phase::End if held => striker.release(false, window, cx),
                    Phase::Lost if held => striker.release(true, window, cx),
                    Phase::Move | Phase::End | Phase::Lost => {}
                }
            }
        });
        let shortcut = self.shortcut.as_ref().map(|key| key.to_lowercase());
        let on_key_down = {
            let striker = striker.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let key = event.keystroke.key.as_str();
                let strikes = matches!(key, "enter" | "space")
                    || shortcut.as_deref() == Some(&*key.to_lowercase());
                if !is_plain(event) || !strikes {
                    return;
                }
                cx.stop_propagation();
                if !event.is_held {
                    striker.hit(Owner::Key(key.to_string()), window, cx);
                }
            }
        };

        let hovered = control.hovered();
        let (fill, text, corner) = match (active, hovered) {
            (true, _) => (theme.pink, theme.ink, None),
            (_, true) => (theme.panel, theme.pink, Some((9.0, theme.paper))),
            _ => (theme.panel, theme.paper, Some((6.0, theme.pink))),
        };
        let edge = theme.line;
        let width = self.width.round().max(SIDE);
        let wide = width - MARGIN;
        let face = drawing(wide, 56.0, move |pen, _| {
            pen.rect(0.0, 0.0, wide, 54.0, fill);
            if let Some((arm, color)) = corner {
                pen.outline(0.0, 0.0, wide, 54.0, edge);
                pen.rect(0.0, 54.0, wide, 2.0, edge);
                corners(pen, wide, arm, color);
            }
        });
        let button = div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(SIDE))
            .when(hovered && !active, |button| button.bg(theme.panel))
            .child(
                div()
                    .absolute()
                    .left(px(5.0))
                    // A struck pad sinks by two pixels.
                    .top(px(if active { 6.0 } else { 4.0 }))
                    .child(face)
                    .child(
                        div()
                            .absolute()
                            .top(px(21.0))
                            .left(px(3.0))
                            .w(px(wide - 6.0))
                            .flex()
                            .justify_center()
                            // Half the space after the last glyph, to center the others.
                            .child(
                                Text::new(reading.action.clone())
                                    .shift(0.5, 0.0)
                                    .truncate()
                                    .color(text),
                            ),
                    ),
            )
            .ringed(control.focus_visible(window) && !active, theme.pink)
            .child(sheet);
        let button = control
            .attach(button, cx)
            .role(Role::Button)
            .aria_label(reading.action.clone())
            .when_some(self.shortcut, |button, shortcut| {
                button.aria_keyshortcuts(shortcut)
            })
            .when(!disabled, |button| {
                let released = striker.clone();
                button
                    .on_key_down(on_key_down)
                    .on_key_up(move |event: &KeyUpEvent, window, cx| {
                        let key = Owner::Key(event.keystroke.key.clone());
                        if released.owner(cx) == Some(key) {
                            released.release(false, window, cx);
                        }
                    })
                    // Assistive technology presses and lets go in one.
                    .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                        if striker.owner(cx).is_none() {
                            striker.hit(Owner::Key("click".into()), window, cx);
                            striker.release(false, window, cx);
                        }
                    })
            });

        let om = self.om;
        let binding = om.binding.render(&reading, |binding| binding, window, cx);
        let held = |seconds: f64| {
            Value::new(format!("{seconds:.2}"))
                .treatment(Treatment::Plain)
                .om(ValueOm::new().prefix("LAST HOLD").unit("s"))
        };
        let hold = om.hold.render(&reading, held, window, cx);
        let rate = |hertz: f64| {
            Value::new(hertz)
                .treatment(Treatment::Plain)
                .om(ValueOm::new().prefix("REPEAT").unit("Hz"))
        };
        let repeat = om.repeat.render(&reading, rate, window, cx);
        let level = |pressure: f64| pressure_level(&id, pressure);
        let pressure = om.pressure.render(&reading, level, window, cx);

        let timed = hold.is_some() || repeat.is_some();
        let row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(button)
            .children(binding)
            .when(timed, |row| {
                row.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(6.0))
                        .ml(px(8.0))
                        .children(hold)
                        .children(repeat),
                )
            });
        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.0))
            .child(row)
            .children(pressure);
        self.shell.wrap(&reading, core, window, cx)
    }
}
