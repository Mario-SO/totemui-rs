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
use crate::internal::range::{expect, from_fraction, nudge, pixels, setting, to_fraction};
use crate::internal::state::{Handler, on_blur};
use crate::internal::wheel::wheel;
use crate::readouts::{Binding, Delta, Label, Meter, Scale, Sparkline, Treatment, Value};
use crate::theme::Theme;
use crate::types::{Curve, Edit, EditSource, Orientation, RangeError, Tone};

/// What a [`Fader`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct FaderReading {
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
    /// The direction of travel.
    pub orientation: Orientation,
    /// Whether a gesture is moving it.
    pub active: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`Fader`]. All are off by default.
#[derive(Default)]
pub struct FaderOm {
    label: Part<FaderReading, Label>,
    value: Part<FaderReading, Value>,
    scale: Part<FaderReading, Scale>,
    meter: Supplied<FaderReading, Meter>,
    peak: Supplied<FaderReading, Value>,
    delta: Supplied<FaderReading, Delta>,
    history: Supplied<FaderReading, Sparkline>,
    binding: Supplied<FaderReading, Binding>,
}

impl FaderOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the label.
    pub fn label(mut self, label: impl Into<Part<FaderReading, Label>>) -> Self {
        self.label = label.into();
        self
    }

    /// Show the value as a number.
    pub fn value(mut self, value: impl Into<Part<FaderReading, Value>>) -> Self {
        self.value = value.into();
        self
    }

    /// Draw a scale along the travel.
    pub fn scale(mut self, scale: impl Into<Part<FaderReading, Scale>>) -> Self {
        self.scale = scale.into();
        self
    }

    /// Show the level that comes out.
    pub fn meter(mut self, meter: impl Into<Supplied<FaderReading, Meter>>) -> Self {
        self.meter = meter.into();
        self
    }

    /// Show the highest level reached, in the unit of the value.
    pub fn peak(mut self, peak: impl Into<Supplied<FaderReading, Value>>) -> Self {
        self.peak = peak.into();
        self
    }

    /// Compare the value with a baseline. The fader keeps the delta's current value up to date.
    pub fn delta(mut self, delta: impl Into<Supplied<FaderReading, Delta>>) -> Self {
        self.delta = delta.into();
        self
    }

    /// Plot where the value has been.
    pub fn history(mut self, history: impl Into<Supplied<FaderReading, Sparkline>>) -> Self {
        self.history = history.into();
        self
    }

    /// Name the control that moves it.
    pub fn binding(mut self, binding: impl Into<Supplied<FaderReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }
}

/// A value on a straight travel.
///
/// Drag it, or use the arrow keys, Page Up, Page Down, Home and End. Shift makes a drag ten times
/// finer. Escape puts the value back while a gesture is going on, and a double click, Delete or
/// Backspace restores the default value if it has one.
///
/// ```
/// use totemui::{Curve, Fader, FaderOm, Part, Value, ValueOm};
///
/// let cutoff = Fader::new("cutoff", "CUTOFF", 440.0)
///     .range(20, 20_000)
///     .curve(Curve::Log)
///     .default_value(1000)
///     .om(FaderOm::new()
///         .label(true)
///         .value(Part::with(|value: Value| value.om(ValueOm::new().unit("HZ"))))
///         .scale(true));
/// ```
///
/// # Panics
///
/// If the range is empty, the step does not divide it, a number is not finite, or a
/// [`Curve::Log`] starts at zero or below.
#[derive(IntoElement)]
pub struct Fader {
    id: ElementId,
    label: SharedString,
    value: f64,
    travel: Rail,
    default_value: Option<f64>,
    length: f32,
    orientation: Orientation,
    wheel: bool,
    disabled: bool,
    on_change: Option<Handler<f64>>,
    on_commit: Option<Handler<Edit<f64>>>,
    om: FaderOm,
    shell: Shell<FaderReading>,
}

impl Fader {
    /// A fader from 0 to 100 in steps of 1.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<f64>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            travel: Rail {
                min: 0.0,
                max: 100.0,
                step: 1.0,
                curve: Curve::Linear,
            },
            default_value: None,
            length: 181.0,
            orientation: Orientation::Horizontal,
            wheel: false,
            disabled: false,
            on_change: None,
            on_commit: None,
            om: FaderOm::new(),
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
        (self.travel.min, self.travel.max) = (min.into(), max.into());
        self
    }

    /// The spacing of values. It has to divide the range.
    pub fn step(mut self, step: impl Into<f64>) -> Self {
        self.travel.step = step.into();
        self
    }

    /// The spacing of values along the travel.
    pub fn curve(mut self, curve: Curve) -> Self {
        self.travel.curve = curve;
        self
    }

    /// The value a double click, Delete or Backspace restores.
    pub fn default_value(mut self, value: impl Into<f64>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    /// The travel in pixels. The default is 181.
    pub fn length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    /// The direction of travel.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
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
    pub fn om(mut self, om: FaderOm) -> Self {
        self.om = om;
        self
    }
}

/// The values along a travel.
#[derive(Clone, Copy)]
struct Rail {
    min: f64,
    max: f64,
    step: f64,
    curve: Curve,
}

impl Rail {
    fn settle(self, value: f64) -> Result<f64, RangeError> {
        setting(value, self.min, self.max, self.step)
    }

    fn fraction(self, value: f64) -> Result<f64, RangeError> {
        to_fraction(value, self.min, self.max, self.curve)
    }

    fn at(self, fraction: f64) -> Result<f64, RangeError> {
        let fraction = fraction.clamp(0.0, 1.0);
        self.settle(from_fraction(fraction, self.min, self.max, self.curve)?)
    }

    fn nudge(self, value: f64, count: f64) -> Result<f64, RangeError> {
        nudge(value, count, self.min, self.max, self.step, self.curve)
    }

    /// Where a key takes the value, if it is one that moves a fader.
    fn press(self, key: &str, value: f64) -> Option<Result<f64, RangeError>> {
        // A tenth of the travel, but at least one step.
        let page = match self.curve {
            Curve::Linear => ((self.max - self.min) / self.step / 10.0).max(1.0),
            Curve::Log => 10.0,
        };
        let count = match key {
            "left" | "down" => -1.0,
            "right" | "up" => 1.0,
            "pagedown" => -page,
            "pageup" => page,
            "home" => return Some(Ok(self.min)),
            "end" => return Some(Ok(self.max)),
            _ => return None,
        };
        Some(self.nudge(value, count))
    }
}

/// How the handle looks.
#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Idle,
    /// A pixel larger.
    Hovered,
    /// Solid.
    Active,
}

#[derive(Clone, Copy)]
struct Look {
    handle: Handle,
    rail: Hsla,
    face: Hsla,
    ink: Hsla,
}

impl Look {
    /// Draw a rail of `length` pixels with the handle's center at `offset`.
    fn draw(self, pen: &mut Pen, vertical: bool, length: f32, offset: f32) {
        // Along the travel and across it, as a rectangle on screen.
        let place = |pen: &mut Pen, start: f32, across: f32, size: f32, depth: f32, color| {
            if vertical {
                pen.rect(across, length - start - size, depth, size, color);
            } else {
                pen.rect(start, across, size, depth, color);
            }
        };
        // The rail stops short of the handle on both sides.
        let (before, after) = (offset - 7.0, offset + 8.0);
        place(pen, 0.0, 10.0, before, 1.0, self.rail);
        place(pen, after, 10.0, length - after, 1.0, self.rail);
        for end in [0.0, length - 1.0] {
            if end < before || end >= after {
                place(pen, end, 8.0, 1.0, 5.0, self.rail);
            }
        }

        place(pen, before, 10.0, 15.0, 1.0, self.rail);
        let mut diamond = |radius: i32, color| {
            for row in -radius..=radius {
                let half = (radius - row.abs()) as f32;
                let start = offset - half;
                place(pen, start, 10.0 + row as f32, 2.0 * half + 1.0, 1.0, color);
            }
        };
        match self.handle {
            Handle::Idle => {
                diamond(6, self.face);
                diamond(3, self.ink);
            }
            Handle::Hovered => {
                diamond(7, self.face);
                diamond(4, self.ink);
            }
            Handle::Active => return diamond(6, self.face),
        }
        place(pen, offset, 9.0, 1.0, 3.0, self.face);
    }
}

impl Regions for Fader {
    type Reading = FaderReading;

    fn shell(&mut self) -> &mut Shell<FaderReading> {
        &mut self.shell
    }
}

impl RenderOnce for Fader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            travel,
            orientation,
            disabled,
            ..
        } = self;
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
        let value = expect("Fader", travel.settle(editing.get(cx)));
        let fraction = expect("Fader", travel.fraction(value));
        let default = self
            .default_value
            .map(|value| expect("Fader", travel.settle(value)));
        let length = expect("Fader", pixels(self.length, 24.0));
        let vertical = orientation.is_vertical();
        let active = editing.is_active(cx);
        let reading = FaderReading {
            label: self.label,
            value,
            min: travel.min,
            max: travel.max,
            step: travel.step,
            fraction,
            orientation,
            active,
            disabled,
        };

        // The bounds were checked above, so these only fail if a handler ran with a stale value.
        let live = {
            let editing = editing.clone();
            move |cx: &App| travel.settle(editing.get(cx)).unwrap_or(value)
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
            move |window, cx| editing.finish(window, cx)
        });
        let sheet = drag_sheet(&id, !disabled, window, cx, {
            let (editing, live, restore) = (editing.clone(), live.clone(), restore.clone());
            let room = f64::from(length - 1.0);
            move |drag: &Drag, window: &mut Window, cx: &mut App| {
                // Count from the middle of the first pixel.
                let pixel = if vertical {
                    room + 0.5 - drag.y
                } else {
                    drag.x - 0.5
                };
                match drag.phase {
                    Phase::Start => {
                        let handle = travel.fraction(live(cx)).unwrap_or_default() * room;
                        let start = Travel::new(pixel, handle, drag.fine);
                        editing.begin(EditSource::Pointer, Some(start), window, cx);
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
                let Some(mut position) = editing.session(cx).and_then(|session| session.drag)
                else {
                    return;
                };
                let along = position.follow(pixel, drag.fine);
                editing.set_drag(position, cx);
                if let Ok(next) = travel.at(along / room) {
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
                } else if let Some(next) = travel.press(key, live(cx)) {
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
                if let Ok(next) = travel.nudge(live(cx), count) {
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
                    if let Ok(next) = travel.nudge(live(cx), count) {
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
            handle: if active {
                Handle::Active
            } else if hovered {
                Handle::Hovered
            } else {
                Handle::Idle
            },
            rail: if hovered { theme.paper } else { theme.muted },
            face: if active { theme.paper } else { theme.pink },
            ink: theme.ink,
        };
        let offset = (f64::from(length - 1.0) * fraction).round() as f32;
        let (width, height) = if vertical {
            (20.0, length)
        } else {
            (length, 20.0)
        };
        let handle = div()
            .relative()
            .flex_none()
            .when(hovered, |control| control.bg(theme.panel))
            .child(drawing(width, height, move |pen, _| {
                look.draw(pen, vertical, length, offset);
            }))
            .ringed(focused, theme.pink)
            .child(sheet);
        let slider = control
            .attach(handle, cx)
            .role(Role::Slider)
            .aria_label(reading.label.clone())
            .aria_orientation(orientation.into())
            .aria_numeric_value(value)
            .aria_min_numeric_value(travel.min)
            .aria_max_numeric_value(travel.max)
            .aria_numeric_value_step(travel.step)
            .when(!disabled, |slider| {
                slider
                    .on_key_down(on_key_down)
                    .on_key_up(move |event, window, cx| {
                        let moves = travel.press(&event.keystroke.key, travel.min).is_some();
                        if moves && editing.source(cx) == Some(EditSource::Keyboard) {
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
        let mut unit = None;
        let number = om.value.render_with(
            &reading,
            || Value::new(value),
            |value| {
                unit = value.unit_text();
                value
            },
            window,
            cx,
        );
        let binding = om.binding.render(&reading, |binding| binding, window, cx);
        let scale = om.scale.render_with(
            &reading,
            || {
                Scale::new(travel.min, travel.max)
                    .orientation(orientation)
                    .curve(travel.curve)
            },
            |scale| scale.length_or(length),
            window,
            cx,
        );
        let plot = |plot: Sparkline| {
            let plot = plot.latest_or(false);
            if vertical {
                plot
            } else {
                plot.width_or(length - 16.0)
            }
        };
        let history = om.history.render(&reading, plot, window, cx);
        let output = |meter: Meter| {
            let meter = meter.scale_or(false);
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(4.0))
                .child(Label::new("OUT").tone(Tone::Muted).inside())
                .child(if vertical {
                    meter
                } else {
                    meter.length_or(length)
                })
        };
        let meter = om.meter.render(&reading, output, window, cx);
        let highest = |peak: Value| peak.treatment_or(Treatment::Plain).captioned("PEAK", unit);
        let peak = om.peak.render(&reading, highest, window, cx);
        let follow = |delta: Delta| delta.follow(value);
        let delta = om.delta.render(&reading, follow, window, cx);

        let group = div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(2.0))
            .when(!vertical, |group| group.flex_col())
            .child(slider)
            .children(scale);
        let core = div()
            .flex()
            .items_start()
            .gap_x(px(12.0))
            .gap_y(px(6.0))
            .map(|core| {
                if vertical {
                    core.flex_col()
                } else {
                    core.flex_wrap().w(px(length))
                }
            })
            .children(label)
            .children(number)
            .children(binding)
            .child(group)
            .children(history)
            .children(meter)
            .children(peak)
            .children(delta);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINEAR: Rail = Rail {
        min: 0.0,
        max: 100.0,
        step: 1.0,
        curve: Curve::Linear,
    };

    #[test]
    fn keys_move_by_a_step_or_a_tenth() {
        let press = |key| LINEAR.press(key, 50.0).map(Result::unwrap);
        assert_eq!(press("right"), Some(51.0));
        assert_eq!(press("down"), Some(49.0));
        assert_eq!(press("pageup"), Some(60.0));
        assert_eq!(press("home"), Some(0.0));
        assert_eq!(press("end"), Some(100.0));
        assert_eq!(press("a"), None);
    }

    #[test]
    fn a_page_is_never_less_than_a_step() {
        let coarse = Rail {
            step: 50.0,
            ..LINEAR
        };
        assert_eq!(coarse.press("pageup", 0.0), Some(Ok(50.0)));
    }

    #[test]
    fn places_on_a_travel_become_values() {
        assert_eq!(LINEAR.at(0.254), Ok(25.0));
        assert_eq!(LINEAR.at(-3.0), Ok(0.0));
        let log = Rail {
            min: 1.0,
            max: 10_001.0,
            curve: Curve::Log,
            ..LINEAR
        };
        assert_eq!(log.at(0.5), Ok(100.0));
    }
}
