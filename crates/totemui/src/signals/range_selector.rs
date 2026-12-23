use std::rc::Rc;

use gpui::{
    AccessibleAction, AnyElement, App, ElementId, Hsla, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder, px,
};

use super::scrubber::{LANE, rail};
use crate::internal::control::{Control, DISABLED_OPACITY, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::gesture::Editing;
use crate::internal::number::tidy;
use crate::internal::part::{Part, PartKind, Supplied};
use crate::internal::pixels::{Pen, drawing};
use crate::internal::pointer::{Drag, Phase, drag_sheet};
use crate::internal::range::{expect, pixels, press, setting};
use crate::internal::state::{Handler, key, on_blur};
use crate::internal::timeline::{duration_text, time_pixel};
use crate::internal::trace::Plot;
use crate::readouts::{Binding, Label, Scale, Sparkline, Treatment, Value, ValueOm};
use crate::theme::Theme;
use crate::types::{Curve, Edit, EditSource, Interval, RangeError};

/// What a [`RangeSelector`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct RangeSelectorReading {
    /// What it selects.
    pub label: SharedString,
    /// The selected range.
    pub value: Interval,
    /// The lowest value there is.
    pub min: f64,
    /// The highest value there is.
    pub max: f64,
    /// The spacing of values.
    pub step: f64,
    /// The least distance between the ends.
    pub min_span: f64,
    /// The distance between the ends.
    pub span: f64,
    /// Whether a gesture is moving an end.
    pub active: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`RangeSelector`]. All are off by default.
#[derive(Default)]
pub struct RangeSelectorOm {
    label: Part<RangeSelectorReading, Label>,
    endpoints: Part<RangeSelectorReading, (Value, Value)>,
    span: Part<RangeSelectorReading, Value>,
    scale: Part<RangeSelectorReading, Scale>,
    distribution: Supplied<RangeSelectorReading, Sparkline>,
    binding: Supplied<RangeSelectorReading, Binding>,
}

impl RangeSelectorOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Name what it selects.
    pub fn label(mut self, label: impl Into<Part<RangeSelectorReading, Label>>) -> Self {
        self.label = label.into();
        self
    }

    /// Show both ends, as minutes and seconds. [`Part::with`] adjusts the pair of values.
    pub fn endpoints(
        mut self,
        endpoints: impl Into<Part<RangeSelectorReading, (Value, Value)>>,
    ) -> Self {
        self.endpoints = endpoints.into();
        self
    }

    /// Show the distance between the ends, in seconds.
    pub fn span(mut self, span: impl Into<Part<RangeSelectorReading, Value>>) -> Self {
        self.span = span.into();
        self
    }

    /// Put a scale below the lane.
    pub fn scale(mut self, scale: impl Into<Part<RangeSelectorReading, Scale>>) -> Self {
        self.scale = scale.into();
        self
    }

    /// Plot what there is to select from. It is drawn as bars unless told otherwise.
    pub fn distribution(
        mut self,
        distribution: impl Into<Supplied<RangeSelectorReading, Sparkline>>,
    ) -> Self {
        self.distribution = distribution.into();
        self
    }

    /// Name the control that moves it.
    pub fn binding(mut self, binding: impl Into<Supplied<RangeSelectorReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }
}

/// A stretch of a longer range, with a handle at each end.
///
/// A drag moves the nearest handle. Each handle has focus of its own, and moves with the arrow
/// keys, Page Up, Page Down, Home and End. Escape puts both back while a gesture is going on.
///
/// ```
/// use totemui::{RangeSelector, RangeSelectorOm};
///
/// let repeat = RangeSelector::new("loop", "LOOP", (12.0, 36.0))
///     .range(0, 60)
///     .min_span(1)
///     .om(RangeSelectorOm::new().endpoints(true).span(true));
/// ```
///
/// # Panics
///
/// If the range is empty, the step does not divide it, the least span does not fit in it, or a
/// number is not finite.
#[derive(IntoElement)]
pub struct RangeSelector {
    id: ElementId,
    label: SharedString,
    value: Interval,
    min: f64,
    max: f64,
    step: f64,
    min_span: f64,
    length: f32,
    disabled: bool,
    on_change: Option<Handler<Interval>>,
    on_commit: Option<Handler<Edit<Interval>>>,
    om: RangeSelectorOm,
    shell: Shell<RangeSelectorReading>,
}

impl RangeSelector {
    /// A selector from 0 to 100 in steps of 1.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<Interval>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            min_span: 0.0,
            length: 181.0,
            disabled: false,
            on_change: None,
            on_commit: None,
            om: RangeSelectorOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `value`.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&Interval, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this once per gesture, when it settles on another range.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<Interval>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// The values there are to select from.
    pub fn range(mut self, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        (self.min, self.max) = (min.into(), max.into());
        self
    }

    /// The spacing of values. It has to divide the range.
    pub fn step(mut self, step: impl Into<f64>) -> Self {
        self.step = step.into();
        self
    }

    /// The least distance between the ends, rounded up to whole steps.
    pub fn min_span(mut self, min_span: impl Into<f64>) -> Self {
        self.min_span = min_span.into();
        self
    }

    /// The travel in pixels. The default is 181.
    pub fn length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: RangeSelectorOm) -> Self {
        self.om = om;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Thumb {
    Start,
    End,
}

/// What a gesture is holding.
#[derive(Clone, Copy)]
struct Hold {
    thumb: Thumb,
    /// Both handles are under the pointer, so its first movement picks one.
    coincident: bool,
}

/// The values there are to select from.
#[derive(Clone, Copy)]
struct Span {
    min: f64,
    max: f64,
    step: f64,
    /// The least span in whole steps.
    gap: f64,
}

impl Span {
    fn new(min: f64, max: f64, step: f64, min_span: f64) -> Result<Self, RangeError> {
        if !(0.0..=max - min).contains(&min_span) {
            return Err(RangeError::new("Expected 0 ≤ min_span ≤ max - min"));
        }
        let gap = tidy(min_span / step).ceil() * step;
        let span = Self {
            min,
            max,
            step,
            gap,
        };
        span.snap(min)?;
        Ok(span)
    }

    fn snap(self, value: f64) -> Result<f64, RangeError> {
        setting(value, self.min, self.max, self.step)
    }

    /// The nearest range that is on the steps and long enough.
    fn settle(self, Interval { start, end }: Interval) -> Result<Interval, RangeError> {
        let start = self.snap(start)?.min(self.snap(self.max - self.gap)?);
        let end = self.snap(end)?.max(self.snap(start + self.gap)?);
        Ok(Interval { start, end })
    }

    /// The lowest and the highest value a handle can take while the other one stays.
    fn room(self, thumb: Thumb, value: Interval) -> Result<(f64, f64), RangeError> {
        Ok(match thumb {
            Thumb::Start => (self.min, self.snap(value.end - self.gap)?),
            Thumb::End => (self.snap(value.start + self.gap)?, self.max),
        })
    }

    fn put(self, thumb: Thumb, value: Interval, next: f64) -> Result<Interval, RangeError> {
        let (low, high) = self.room(thumb, value)?;
        let next = self.snap(next)?.clamp(low, high);
        Ok(match thumb {
            Thumb::Start => Interval::new(next, value.end),
            Thumb::End => Interval::new(value.start, next),
        })
    }

    /// Where a key takes a handle, if it is one that moves it.
    fn press(self, thumb: Thumb, value: Interval, key: &str) -> Option<Interval> {
        let (low, high) = self.room(thumb, value).ok()?;
        // The other handle may leave no room at all, and a key still belongs to this one.
        let high = high.max(low + self.step);
        let next = press(key, thumb.of(value), low, high, self.step, Curve::Linear)?.ok()?;
        self.put(thumb, value, next).ok()
    }
}

impl Thumb {
    fn of(self, value: Interval) -> f64 {
        match self {
            Self::Start => value.start,
            Self::End => value.end,
        }
    }
}

fn timestamp(seconds: f64) -> String {
    let sign = if seconds < 0.0 { "-" } else { "" };
    let text = duration_text(seconds).unwrap_or_default();
    format!("{sign}{text}")
}

/// How the brackets look.
#[derive(Clone, Copy)]
struct Bracket {
    top: f32,
    width: f32,
    stroke: f32,
    /// How far it reaches past the value it stands for.
    offset: f32,
    color: Hsla,
}

impl Bracket {
    fn draw(self, pen: &mut Pen, at: f32, thumb: Thumb) {
        let Self {
            top, width, stroke, ..
        } = self;
        let height = LANE + 1.0 - 2.0 * top;
        let (left, spine) = match thumb {
            Thumb::Start => (at - self.offset, 0.0),
            Thumb::End => (at + 1.0 + self.offset - width, width - stroke),
        };
        pen.rect(left, top, width, 1.0, self.color);
        pen.rect(left, top + height - 1.0, width, 1.0, self.color);
        pen.rect(left + spine, top, stroke, height, self.color);
    }
}

impl Regions for RangeSelector {
    type Reading = RangeSelectorReading;

    fn shell(&mut self) -> &mut Shell<RangeSelectorReading> {
        &mut self.shell
    }
}

impl RenderOnce for RangeSelector {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            min,
            max,
            step,
            min_span,
            disabled,
            ..
        } = self;
        let span = expect("RangeSelector", Span::new(min, max, step, min_span));
        let bound = expect("RangeSelector", span.settle(self.value));
        let editing = Editing::<Interval, Hold>::new(
            &id,
            bound,
            self.on_change,
            self.on_commit,
            disabled,
            window,
            cx,
        );
        editing.cancel_if_disabled(window, cx);
        let value = expect("RangeSelector", span.settle(editing.get(cx)));
        let length = expect("RangeSelector", pixels(self.length, 24.0));
        let active = editing.is_active(cx);
        let reading = RangeSelectorReading {
            label: self.label,
            value,
            min,
            max,
            step,
            min_span,
            span: tidy(value.end - value.start),
            active,
            disabled,
        };

        // The bounds were checked above, so these only fail if a handler ran with a stale value.
        let live = {
            let editing = editing.clone();
            move |cx: &App| span.settle(editing.get(cx)).unwrap_or(value)
        };
        let thumbs = [(Thumb::Start, "start"), (Thumb::End, "end")].map(|(thumb, name)| {
            let id = key(&id, name);
            let control = Control::new(&id, disabled, window, cx);
            let focus = control.focus_handle(cx);
            on_blur(&id, &focus, window, cx, {
                let editing = editing.clone();
                move |window, cx| {
                    let hold = editing.session(cx).and_then(|session| session.drag);
                    if hold.is_some_and(|hold| hold.thumb == thumb) {
                        editing.finish(window, cx);
                    }
                }
            });
            (thumb, name, control, focus)
        });

        let sheet = drag_sheet(&id, !disabled, window, cx, {
            let (editing, live) = (editing.clone(), live.clone());
            let [start, end] = thumbs.each_ref().map(|(.., focus)| focus.clone());
            let focus = move |thumb, window: &mut Window, cx: &mut App| {
                let handle = if thumb == Thumb::Start { &start } else { &end };
                window.focus(handle, cx);
            };
            let room = f64::from(length - 1.0);
            move |drag: &Drag, window: &mut Window, cx: &mut App| {
                // Count from the middle of the first pixel.
                let next = min + (drag.x - 0.5) / room * (max - min);
                let now = live(cx);
                let Ok(snapped) = span.snap(next) else {
                    return;
                };
                let hold = match drag.phase {
                    Phase::Start => {
                        // Otherwise both handles would claim focus.
                        window.prevent_default();
                        let hold = Hold {
                            thumb: if next <= (now.start + now.end) / 2.0 {
                                Thumb::Start
                            } else {
                                Thumb::End
                            },
                            coincident: now.start == now.end && snapped == now.start,
                        };
                        focus(hold.thumb, window, cx);
                        editing.begin(EditSource::Pointer, Some(hold), window, cx);
                        hold
                    }
                    Phase::Move => {
                        let session = editing.session(cx);
                        let ours = session.filter(|it| it.source == EditSource::Pointer);
                        let Some(mut hold) = ours.and_then(|session| session.drag) else {
                            return;
                        };
                        if hold.coincident {
                            if snapped == now.start {
                                return;
                            }
                            hold = Hold {
                                thumb: if next < now.start {
                                    Thumb::Start
                                } else {
                                    Thumb::End
                                },
                                coincident: false,
                            };
                            editing.set_drag(hold, cx);
                            focus(hold.thumb, window, cx);
                        }
                        hold
                    }
                    Phase::End => return editing.finish(window, cx),
                    Phase::Lost => return editing.cancel(window, cx),
                };
                if let Ok(next) = span.put(hold.thumb, now, next) {
                    editing.set(next, window, cx);
                }
            }
        });

        let focused = !active
            && thumbs
                .iter()
                .any(|(_, _, control, _)| control.focus_visible(window));
        let hovered = !active && thumbs[0].2.hovered();
        let sliders = thumbs.map(|(thumb, name, control, _)| {
            let (low, high) = span.room(thumb, value).unwrap_or((min, max));
            let slider = control
                .attach(div().absolute().inset_0(), cx)
                .role(Role::Slider)
                .aria_label(format!("{} {name}", reading.label))
                .aria_numeric_value(thumb.of(value))
                .aria_min_numeric_value(low)
                .aria_max_numeric_value(high)
                .aria_numeric_value_step(step);
            if disabled {
                return slider;
            }
            let on_key_down = {
                let (editing, live) = (editing.clone(), live.clone());
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    if !is_plain(event) {
                        return;
                    }
                    let key = event.keystroke.key.as_str();
                    let source = editing.source(cx);
                    if key == "escape" && source.is_some() {
                        editing.cancel(window, cx);
                    } else if let Some(next) = span.press(thumb, live(cx), key) {
                        if source.is_none() {
                            let hold = Hold {
                                thumb,
                                coincident: false,
                            };
                            editing.begin(EditSource::Keyboard, Some(hold), window, cx);
                        }
                        if source != Some(EditSource::Pointer) {
                            editing.set(next, window, cx);
                        }
                    } else {
                        return;
                    }
                    cx.stop_propagation();
                }
            };
            let press = |key: &'static str| {
                let (editing, live) = (editing.clone(), live.clone());
                move |window: &mut Window, cx: &mut App| {
                    if let Some(next) = span.press(thumb, live(cx), key) {
                        editing.apply(next, EditSource::Keyboard, window, cx);
                    }
                }
            };
            let (more, less) = (press("right"), press("left"));
            let editing = editing.clone();
            slider
                .on_key_down(on_key_down)
                .on_key_up(move |event, window, cx| {
                    let moves = span.press(thumb, value, &event.keystroke.key).is_some();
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
        });

        let place = |at| {
            let whole = Interval::new(min, max);
            expect("RangeSelector", time_pixel(at, whole, length))
        };
        let (start, end) = (place(value.start), place(value.end));
        let bracket = if active {
            Bracket {
                top: 6.0,
                width: 6.0,
                stroke: 3.0,
                offset: 1.0,
                color: theme.paper,
            }
        } else {
            let (top, width, color) = if hovered {
                (3.0, 7.0, theme.paper)
            } else {
                (4.0, 5.0, theme.pink)
            };
            Bracket {
                top,
                width,
                stroke: 1.0,
                offset: 0.0,
                color,
            }
        };
        let lane = drawing(length, LANE, move |pen, _| {
            if hovered {
                pen.rect(0.0, 0.0, length, LANE, theme.panel);
            }
            if focused {
                pen.outline(0.0, 0.0, length, LANE, theme.pink);
            }
            rail(pen, length, if hovered { theme.paper } else { theme.muted });
            let interval = if active { theme.paper } else { theme.blue };
            pen.rect(start, 10.0, end - start + 1.0, 1.0, interval);
            bracket.draw(pen, start, Thumb::Start);
            bracket.draw(pen, end, Thumb::End);
        });
        let control = div()
            .relative()
            .flex_none()
            .w(px(length))
            .h(px(LANE))
            .overflow_hidden()
            .when(disabled, |control| control.opacity(DISABLED_OPACITY))
            .child(lane)
            .children(sliders)
            .child(sheet);

        let om = self.om;
        let text = reading.label.clone();
        let label = om.label.render_with(
            &reading,
            || Label::new(text),
            |label| label.inside(),
            window,
            cx,
        );
        let distance = om.span.render(
            &reading,
            || Value::new(reading.span).om(ValueOm::new().prefix("SPAN").unit("s")),
            window,
            cx,
        );
        let scale = om.scale.render_with(
            &reading,
            || Scale::new(min, max),
            |scale| scale.length_or(length),
            window,
            cx,
        );
        let endpoint = |value: f64, prefix: &'static str| {
            Value::new(value)
                .treatment(Treatment::Plain)
                .format(timestamp)
                .om(ValueOm::new().prefix(prefix))
        };
        let pair = (endpoint(value.start, "IN"), endpoint(value.end, "OUT"));
        let both = |(start, end): (Value, Value)| -> Vec<AnyElement> {
            vec![start.into_any_element(), end.into_any_element()]
        };
        // Each end wraps on its own.
        let endpoints = match om.endpoints.0 {
            PartKind::Off => Vec::new(),
            PartKind::On => both(pair),
            PartKind::With(adjust) => both(adjust(pair)),
            PartKind::Custom(draw) => vec![draw(&reading, window, cx)],
        };
        let bars = |plot: Sparkline| {
            plot.plot_or(Plot::Bars)
                .width_or(length - 16.0)
                .latest_or(false)
        };
        let distribution = om.distribution.render(&reading, bars, window, cx);
        let binding = om.binding.render(&reading, |binding| binding, window, cx);

        let track = div()
            .flex()
            .flex_col()
            .flex_none()
            .items_start()
            .gap(px(2.0))
            .child(control)
            .children(scale);
        let core = div()
            .id(id)
            .role(Role::Group)
            .aria_label(reading.label.clone())
            .flex()
            .flex_wrap()
            .items_start()
            .w(px(length))
            .gap_x(px(12.0))
            .gap_y(px(6.0))
            .children(label)
            .children(distance)
            .child(track)
            .children(endpoints)
            .children(distribution)
            .children(binding);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span() -> Span {
        Span::new(0.0, 10.0, 1.0, 1.5).unwrap()
    }

    #[test]
    fn keeps_the_ends_apart() {
        let settle = |start, end| span().settle(Interval { start, end }).unwrap();
        assert_eq!(settle(4.0, 4.0), Interval::new(4.0, 6.0));
        assert_eq!(settle(10.0, 10.0), Interval::new(8.0, 10.0));
        assert_eq!(settle(7.0, 2.0), Interval::new(7.0, 9.0));
        assert_eq!(settle(-3.0, 4.4), Interval::new(0.0, 4.0));
    }

    #[test]
    fn an_end_stops_at_the_other() {
        let value = Interval::new(2.0, 6.0);
        let put = |thumb, next| span().put(thumb, value, next).unwrap();
        assert_eq!(put(Thumb::Start, 9.0), Interval::new(4.0, 6.0));
        assert_eq!(put(Thumb::End, 0.0), Interval::new(2.0, 4.0));
        let press = |key| span().press(Thumb::End, value, key);
        assert_eq!(press("home"), Some(Interval::new(2.0, 4.0)));
        assert_eq!(press("end"), Some(Interval::new(2.0, 10.0)));
        assert_eq!(press("tab"), None);
    }

    #[test]
    fn rejects_a_span_that_does_not_fit() {
        assert!(Span::new(0.0, 10.0, 1.0, 11.0).is_err());
        assert!(Span::new(0.0, 10.0, 1.0, -1.0).is_err());
    }

    #[test]
    fn timestamps_keep_their_sign() {
        assert_eq!(timestamp(-84.0), "-01:24");
        assert_eq!(timestamp(5.0), "00:05");
    }
}
