use std::rc::Rc;

use gpui::{
    AccessibleAction, App, ElementId, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, Ringed, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::gesture::{Editing, Travel};
use crate::internal::part::{Part, Supplied};
use crate::internal::pixels::{Pen, drawing};
use crate::internal::pointer::{Drag, Phase, drag_sheet};
use crate::internal::range::{expect, nudge, setting, to_fraction};
use crate::internal::state::{Handler, on_blur};
use crate::internal::wheel::wheel;
use crate::readouts::{Binding, Delta, Label, Treatment, Value};
use crate::theme::Theme;
use crate::types::{Curve, Edit, EditSource, RangeError};

/// What an [`Encoder`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct EncoderReading {
    /// What it sets.
    pub label: SharedString,
    /// The value.
    pub value: f64,
    /// The value at the low end.
    pub min: f64,
    /// The value at the high end.
    pub max: f64,
    /// The spacing of values.
    pub step: f64,
    /// The value along the travel, from 0 to 1.
    pub fraction: f64,
    /// Whether a gesture is moving it.
    pub active: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of an [`Encoder`]. All are off by default.
#[derive(Default)]
pub struct EncoderOm {
    label: Part<EncoderReading, Label>,
    value: Part<EncoderReading, Value>,
    secondary_value: Supplied<EncoderReading, Value>,
    limits: Part<EncoderReading, (Value, Value)>,
    step: Part<EncoderReading, Value>,
    delta: Supplied<EncoderReading, Delta>,
    binding: Supplied<EncoderReading, Binding>,
}

impl EncoderOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the label.
    pub fn label(mut self, label: impl Into<Part<EncoderReading, Label>>) -> Self {
        self.label = label.into();
        self
    }

    /// Show the value as a number.
    pub fn value(mut self, value: impl Into<Part<EncoderReading, Value>>) -> Self {
        self.value = value.into();
        self
    }

    /// Show another value beside it, such as what comes out.
    pub fn secondary_value(
        mut self,
        secondary_value: impl Into<Supplied<EncoderReading, Value>>,
    ) -> Self {
        self.secondary_value = secondary_value.into();
        self
    }

    /// Show the lowest and the highest value. [`Part::with`] adjusts the two together.
    pub fn limits(mut self, limits: impl Into<Part<EncoderReading, (Value, Value)>>) -> Self {
        self.limits = limits.into();
        self
    }

    /// Show the spacing of values.
    pub fn step(mut self, step: impl Into<Part<EncoderReading, Value>>) -> Self {
        self.step = step.into();
        self
    }

    /// Compare the value with a baseline. The encoder keeps the delta's current value up to date.
    pub fn delta(mut self, delta: impl Into<Supplied<EncoderReading, Delta>>) -> Self {
        self.delta = delta.into();
        self
    }

    /// Name the control that turns it.
    pub fn binding(mut self, binding: impl Into<Supplied<EncoderReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }
}

/// A value on a knob.
///
/// Drag right or up to raise it, or use the arrow keys, Page Up, Page Down, Home and End. Shift
/// makes a drag ten times finer. Escape puts the value back while a gesture is going on, and a
/// double click, Delete or Backspace restores the default value if it has one.
///
/// ```
/// use totemui::{Encoder, EncoderOm};
///
/// let mix = Encoder::new("mix", "MIX", 0.72)
///     .range(0, 1)
///     .step(0.01)
///     .om(EncoderOm::new().label(true).value(true).limits(true));
/// ```
///
/// # Panics
///
/// If the range is empty, the step does not divide it, a number is not finite, the sensitivity is
/// not above zero, or a [`Curve::Log`] starts at zero or below.
#[derive(IntoElement)]
pub struct Encoder {
    id: ElementId,
    label: SharedString,
    value: f64,
    sweep: Sweep,
    sensitivity: f64,
    default_value: Option<f64>,
    wheel: bool,
    disabled: bool,
    on_change: Option<Handler<f64>>,
    on_commit: Option<Handler<Edit<f64>>>,
    om: EncoderOm,
    shell: Shell<EncoderReading>,
}

impl Encoder {
    /// An encoder from 0 to 100 in steps of 1.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<f64>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            sweep: Sweep {
                min: 0.0,
                max: 100.0,
                step: 1.0,
                curve: Curve::Linear,
            },
            sensitivity: 4.0,
            default_value: None,
            wheel: false,
            disabled: false,
            on_change: None,
            on_commit: None,
            om: EncoderOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `value`.
    pub fn on_change(mut self, on_change: impl Fn(&f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this once per gesture, when it settles on another value.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<f64>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// The values at the low and the high end.
    pub fn range(mut self, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        (self.sweep.min, self.sweep.max) = (min.into(), max.into());
        self
    }

    /// The spacing of values. It has to divide the range.
    pub fn step(mut self, step: impl Into<f64>) -> Self {
        self.sweep.step = step.into();
        self
    }

    /// The spacing of values around the knob.
    pub fn curve(mut self, curve: Curve) -> Self {
        self.sweep.curve = curve;
        self
    }

    /// How many pixels a drag needs for each step. The default is 4.
    pub fn sensitivity(mut self, pixels: impl Into<f64>) -> Self {
        self.sensitivity = pixels.into();
        self
    }

    /// The value a double click, Delete or Backspace restores.
    pub fn default_value(mut self, value: impl Into<f64>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    /// Follow the scroll wheel, which then no longer scrolls the page from here.
    pub fn wheel(mut self, wheel: bool) -> Self {
        self.wheel = wheel;
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: EncoderOm) -> Self {
        self.om = om;
        self
    }
}

/// The values around the knob.
#[derive(Clone, Copy)]
struct Sweep {
    min: f64,
    max: f64,
    step: f64,
    curve: Curve,
}

impl Sweep {
    fn settle(self, value: f64) -> Result<f64, RangeError> {
        setting(value, self.min, self.max, self.step)
    }

    fn nudge(self, value: f64, count: f64) -> Result<f64, RangeError> {
        nudge(value, count, self.min, self.max, self.step, self.curve)
    }

    /// Where a key takes the value, if it is one that turns an encoder.
    fn press(self, key: &str, value: f64) -> Option<Result<f64, RangeError>> {
        let count = match key {
            "left" | "down" => -1.0,
            "right" | "up" => 1.0,
            "pagedown" => -10.0,
            "pageup" => 10.0,
            "home" => return Some(Ok(self.min)),
            "end" => return Some(Ok(self.max)),
            _ => return None,
        };
        Some(self.nudge(value, count))
    }
}

/// Bands of a round shape in the rotor's box of 44 pixels, from the top to the middle: how far
/// each is from the side, and how high it is. The lower half mirrors them.
type Disc = [(f32, f32)];

const RIM: &Disc = &[
    (14.0, 2.0),
    (10.0, 2.0),
    (6.0, 4.0),
    (4.0, 2.0),
    (2.0, 4.0),
    (0.0, 8.0),
];
/// It starts below the first two rows.
const CAP: &Disc = &[(14.0, 2.0), (10.0, 2.0), (8.0, 4.0), (4.0, 4.0), (2.0, 8.0)];

fn disc(pen: &mut Pen, disc: &Disc, mut top: f32, color: Hsla) {
    for &(inset, height) in disc {
        let width = 44.0 - 2.0 * inset;
        pen.rect(inset, top, width, height, color);
        pen.rect(inset, 44.0 - top - height, width, height, color);
        top += height;
    }
}

/// Where the tip of the indicator is, from the center, on its sweep of 270 degrees.
fn tip(fraction: f64) -> (f64, f64) {
    let angle = (fraction - 0.5) * 1.5 * std::f64::consts::PI;
    (nearest(19.0 * angle.sin()), nearest(-19.0 * angle.cos()))
}

/// Round halves up, on either side of zero, so that the indicator is as even as the original.
fn nearest(value: f64) -> f64 {
    (value + 0.5).floor()
}

#[derive(Clone, Copy)]
struct Look {
    rim: Hsla,
    cap: Hsla,
    arm: Hsla,
    tip: Hsla,
}

impl Look {
    fn draw(self, pen: &mut Pen, (x, y): (f64, f64)) {
        disc(pen, RIM, 0.0, self.rim);
        disc(pen, CAP, 2.0, self.cap);
        let length = x.abs().max(y.abs());
        for block in 1..=length as usize {
            let along = block as f64 / length;
            let (x, y) = (nearest(x * along) as f32, nearest(y * along) as f32);
            pen.rect(21.0 + x, 21.0 + y, 2.0, 2.0, self.arm);
        }
        pen.rect(20.0 + x as f32, 20.0 + y as f32, 4.0, 4.0, self.tip);
    }
}

impl Regions for Encoder {
    type Reading = EncoderReading;

    fn shell(&mut self) -> &mut Shell<EncoderReading> {
        &mut self.shell
    }
}

impl RenderOnce for Encoder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            sweep,
            sensitivity,
            disabled,
            ..
        } = self;
        assert!(
            sensitivity.is_finite() && sensitivity > 0.0,
            "Encoder: Expected a positive finite sensitivity"
        );
        let control = Control::new(&id, disabled, window, cx);
        let editing = Editing::<f64, Travel>::new(
            &id,
            self.value,
            self.on_change,
            self.on_commit,
            disabled,
            window,
            cx,
        );
        let value = expect("Encoder", sweep.settle(editing.get(cx)));
        let fraction = expect(
            "Encoder",
            to_fraction(value, sweep.min, sweep.max, sweep.curve),
        );
        let default = self
            .default_value
            .map(|value| expect("Encoder", sweep.settle(value)));
        let active = editing.is_active(cx);
        let reading = EncoderReading {
            label: self.label,
            value,
            min: sweep.min,
            max: sweep.max,
            step: sweep.step,
            fraction,
            active,
            disabled,
        };

        // The bounds were checked above, so these only fail if a handler ran with a stale value.
        let live = {
            let editing = editing.clone();
            move |cx: &App| sweep.settle(editing.get(cx)).unwrap_or(value)
        };
        let restore = {
            let editing = editing.clone();
            move |source, window: &mut Window, cx: &mut App| {
                if let Some(default) = default
                    && editing.source(cx).is_none()
                {
                    editing.apply(default, source, window, cx);
                }
            }
        };

        on_blur(&id, &control.focus_handle(cx), window, cx, {
            let editing = editing.clone();
            move |window, cx| {
                // Without focus nobody can press Escape, so a drag does not go on.
                if editing.source(cx) == Some(EditSource::Pointer) {
                    editing.cancel(window, cx);
                } else {
                    editing.finish(window, cx);
                }
            }
        });
        let sheet = drag_sheet(&id, !disabled, window, cx, {
            let (editing, live, restore) = (editing.clone(), live.clone(), restore.clone());
            move |drag: &Drag, window: &mut Window, cx: &mut App| {
                // Right and up both raise the value.
                let pixel = drag.x - drag.y;
                match drag.phase {
                    Phase::Start => {
                        let start = Travel::new(pixel, 0.0, true);
                        return editing.begin(EditSource::Pointer, Some(start), window, cx);
                    }
                    Phase::Move => {}
                    Phase::End => {
                        editing.finish(window, cx);
                        if drag.clicks > 1 {
                            restore(EditSource::Pointer, window, cx);
                        }
                        return;
                    }
                    Phase::Lost => return editing.cancel(window, cx),
                }
                let Some(session) = editing.session(cx) else {
                    return;
                };
                let Some(mut travel) = session.drag else {
                    return;
                };
                let along = travel.follow(pixel, drag.fine);
                editing.set_drag(travel, cx);
                let start = sweep.settle(session.start).unwrap_or_else(|_| live(cx));
                if let Ok(next) = sweep.nudge(start, (along / sensitivity).trunc()) {
                    editing.set(next, window, cx);
                }
            }
        });

        let on_key_down = {
            let (editing, live) = (editing.clone(), live.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if !is_plain(event) {
                    return;
                }
                let key = event.keystroke.key.as_str();
                let session = editing.session(cx);
                if key == "escape" && session.is_some() {
                    editing.abandon(window, cx);
                } else if matches!(key, "delete" | "backspace") {
                    restore(EditSource::Keyboard, window, cx);
                } else if let Some(next) = sweep.press(key, live(cx)) {
                    let busy =
                        session.is_some_and(|session| session.cancelled || session.drag.is_some());
                    if let Ok(next) = next
                        && !busy
                    {
                        editing.ensure(EditSource::Keyboard, window, cx);
                        editing.set(next, window, cx);
                    }
                } else {
                    return;
                }
                cx.stop_propagation();
            }
        };
        let step_by = |count: f64| {
            let (editing, live) = (editing.clone(), live.clone());
            move |window: &mut Window, cx: &mut App| {
                if let Ok(next) = sweep.nudge(live(cx), count) {
                    editing.apply(next, EditSource::Keyboard, window, cx);
                }
            }
        };
        let (more, less) = (step_by(1.0), step_by(-1.0));
        let on_scroll = (self.wheel && !disabled).then(|| {
            let (turning, settling) = (editing.clone(), editing.clone());
            wheel(
                &id,
                window,
                cx,
                move |count, window, cx| {
                    if turning
                        .source(cx)
                        .is_some_and(|source| source != EditSource::Wheel)
                    {
                        return;
                    }
                    turning.ensure(EditSource::Wheel, window, cx);
                    if let Ok(next) = sweep.nudge(live(cx), count) {
                        turning.set(next, window, cx);
                    }
                },
                move |window, cx| {
                    if settling.source(cx) == Some(EditSource::Wheel) {
                        settling.finish(window, cx);
                    }
                },
            )
        });

        let focused = control.focus_visible(window) && !active;
        let hovered = control.hovered() && !active;
        let look = Look {
            rim: if active {
                theme.pink
            } else if hovered {
                theme.paper
            } else {
                theme.muted
            },
            cap: if active { theme.ink } else { theme.panel },
            arm: theme.pink,
            tip: if active || hovered {
                theme.paper
            } else {
                theme.pink
            },
        };
        let mark = tip(fraction);
        // A held knob sinks by two pixels.
        let top = if active { 8.0 } else { 6.0 };
        let knob = div()
            .relative()
            .flex_none()
            .when(hovered, |knob| knob.bg(theme.panel))
            .child(drawing(56.0, 56.0, move |pen, _| {
                pen.move_by(6.0, top);
                look.draw(pen, mark);
            }))
            .ringed(focused, theme.pink)
            .child(sheet);
        let slider = control
            .attach(knob, cx)
            .role(Role::Slider)
            .aria_label(reading.label.clone())
            .aria_numeric_value(value)
            .aria_min_numeric_value(sweep.min)
            .aria_max_numeric_value(sweep.max)
            .aria_numeric_value_step(sweep.step)
            .when(!disabled, |slider| {
                slider
                    .on_key_down(on_key_down)
                    .on_key_up(move |event, window, cx| {
                        let turns = sweep.press(&event.keystroke.key, sweep.min).is_some();
                        if turns && editing.source(cx) == Some(EditSource::Keyboard) {
                            editing.finish(window, cx);
                        }
                    })
                    .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                        more(window, cx);
                    })
                    .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                        less(window, cx);
                    })
            })
            .when_some(on_scroll, |slider, on_scroll| slider.on_scroll(on_scroll));

        let om = self.om;
        let text = reading.label.clone();
        let label = om.label.render_with(
            &reading,
            || Label::new(text),
            |label| label.inside(),
            window,
            cx,
        );
        let number = om.value.render(&reading, || Value::new(value), window, cx);
        let plain = |value: Value| value.treatment_or(Treatment::Plain);
        let secondary = om.secondary_value.render(&reading, plain, window, cx);
        let ends = |(min, max): (Value, Value)| {
            div()
                .flex()
                .gap(px(12.0))
                .child(plain(min).prefix_or("MIN"))
                .child(plain(max).prefix_or("MAX"))
        };
        let limits = || (Value::new(sweep.min), Value::new(sweep.max));
        let limits = om.limits.render_with(&reading, limits, ends, window, cx);
        let step = om.step.render_with(
            &reading,
            || Value::new(sweep.step),
            |step| plain(step).prefix_or("STEP"),
            window,
            cx,
        );
        let follow = |delta: Delta| delta.follow(value);
        let delta = om.delta.render(&reading, follow, window, cx);
        let binding = om.binding.render(&reading, |binding| binding, window, cx);

        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.0))
            .children(label)
            .child(slider)
            .children(number)
            .children(secondary)
            .children(limits)
            .children(step)
            .children(delta)
            .children(binding);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINEAR: Sweep = Sweep {
        min: 0.0,
        max: 100.0,
        step: 1.0,
        curve: Curve::Linear,
    };

    #[test]
    fn keys_turn_by_one_step_or_ten() {
        let press = |key| LINEAR.press(key, 50.0).map(Result::unwrap);
        assert_eq!(press("up"), Some(51.0));
        assert_eq!(press("left"), Some(49.0));
        assert_eq!(press("pagedown"), Some(40.0));
        assert_eq!(press("home"), Some(0.0));
        assert_eq!(press("end"), Some(100.0));
        assert_eq!(press("a"), None);
    }

    #[test]
    fn the_indicator_sweeps_three_quarters_of_a_turn() {
        assert_eq!(tip(0.0), (-13.0, 13.0));
        assert_eq!(tip(0.5), (0.0, -19.0));
        assert_eq!(tip(1.0), (13.0, 13.0));
    }

    #[test]
    fn both_discs_are_as_high_as_the_rotor() {
        let height = |disc: &Disc| disc.iter().map(|(_, height)| height).sum::<f32>();
        assert_eq!(height(RIM), 22.0);
        assert_eq!(height(CAP), 20.0);
    }
}
