use std::rc::Rc;

use gpui::{
    AccessibleAction, App, ElementId, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::internal::control::{Control, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::gesture::Editing;
use crate::internal::number;
use crate::internal::part::{Part, Supplied, SuppliedKind};
use crate::internal::pixels::{Pen, drawing};
use crate::internal::pointer::{Drag, Phase, drag_sheet};
use crate::internal::range::{expect, pixels, press, setting};
use crate::internal::state::{Handler, on_blur};
use crate::internal::timeline::time_pixel;
use crate::readouts::{Binding, Label, MarkerShape, Playhead, Scale, Time, Treatment, Value};
use crate::theme::Theme;
use crate::types::{Curve, Edit, EditSource, Interval, Tone};

/// A mark on the lane of a [`Scrubber`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrubberMarker {
    /// Where, in seconds. Out of view it is not drawn.
    pub time: f64,
    /// Its shape.
    pub shape: MarkerShape,
    /// Its color. Without one it has the shape's own.
    pub tone: Option<Tone>,
}

impl ScrubberMarker {
    /// A mark at `time` seconds.
    pub fn new(time: impl Into<f64>, shape: MarkerShape) -> Self {
        Self {
            time: time.into(),
            shape,
            tone: None,
        }
    }

    /// The color.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// What a [`Scrubber`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrubberReading {
    /// What it seeks in.
    pub label: SharedString,
    /// The position, in seconds.
    pub value: f64,
    /// The length of the recording, in seconds.
    pub duration: f64,
    /// The spacing of positions, in seconds.
    pub step: f64,
    /// The position along the travel, from 0 to 1.
    pub fraction: f64,
    /// Whether a gesture is moving it.
    pub active: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`Scrubber`]. All are off by default.
#[derive(Default)]
pub struct ScrubberOm {
    label: Part<ScrubberReading, Label>,
    timecode: Part<ScrubberReading, Time>,
    markers: Supplied<ScrubberReading, Vec<ScrubberMarker>>,
    buffered_range: Supplied<ScrubberReading, Interval>,
    scale: Part<ScrubberReading, Scale>,
    binding: Supplied<ScrubberReading, Binding>,
}

impl ScrubberOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Name what it seeks in.
    pub fn label(mut self, label: impl Into<Part<ScrubberReading, Label>>) -> Self {
        self.label = label.into();
        self
    }

    /// Show the position as minutes and seconds.
    pub fn timecode(mut self, timecode: impl Into<Part<ScrubberReading, Time>>) -> Self {
        self.timecode = timecode.into();
        self
    }

    /// Mark moments on the lane.
    pub fn markers(
        mut self,
        markers: impl Into<Supplied<ScrubberReading, Vec<ScrubberMarker>>>,
    ) -> Self {
        self.markers = markers.into();
        self
    }

    /// Underline the seconds that are ready to play.
    pub fn buffered_range(
        mut self,
        buffered: impl Into<Supplied<ScrubberReading, Interval>>,
    ) -> Self {
        self.buffered_range = buffered.into();
        self
    }

    /// Put a scale below the lane.
    pub fn scale(mut self, scale: impl Into<Part<ScrubberReading, Scale>>) -> Self {
        self.scale = scale.into();
        self
    }

    /// Name the control that moves it.
    pub fn binding(mut self, binding: impl Into<Supplied<ScrubberReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }
}

impl<R> From<(f64, f64)> for Supplied<R, Interval> {
    fn from(interval: (f64, f64)) -> Self {
        Interval::from(interval).into()
    }
}

/// A position in a recording.
///
/// Drag it, or use the arrow keys, Page Up, Page Down, Home and End. Escape puts the position back
/// while a gesture is going on.
///
/// ```
/// use totemui::{MarkerShape, Scrubber, ScrubberMarker, ScrubberOm};
///
/// let seek = Scrubber::new("seek", "SEEK", 24, 60).om(ScrubberOm::new()
///     .timecode(true)
///     .markers(vec![ScrubberMarker::new(12, MarkerShape::Square)])
///     .buffered_range((0.0, 48.0)));
/// ```
///
/// # Panics
///
/// If the duration is not positive, the step does not divide it, or a number is not finite.
#[derive(IntoElement)]
pub struct Scrubber {
    id: ElementId,
    label: SharedString,
    value: f64,
    duration: f64,
    step: f64,
    length: f32,
    disabled: bool,
    on_change: Option<Handler<f64>>,
    on_commit: Option<Handler<Edit<f64>>>,
    om: ScrubberOm,
    shell: Shell<ScrubberReading>,
}

impl Scrubber {
    /// A scrubber at `value` seconds of `duration`, in steps of 1.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<f64>,
        duration: impl Into<f64>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            duration: duration.into(),
            step: 1.0,
            length: 181.0,
            disabled: false,
            on_change: None,
            on_commit: None,
            om: ScrubberOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the position: run this with each new one, and pass it back in `value`.
    pub fn on_change(mut self, on_change: impl Fn(&f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this once per gesture, when it settles on another position.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<f64>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// The spacing of positions, in seconds. It has to divide the duration.
    pub fn step(mut self, step: impl Into<f64>) -> Self {
        self.step = step.into();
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
    pub fn om(mut self, om: ScrubberOm) -> Self {
        self.om = om;
        self
    }
}

/// The height of a lane.
pub(crate) const LANE: f32 = 20.0;

/// Draw the line a handle runs along, over the width of a lane.
pub(crate) fn rail(pen: &mut Pen, width: f32, color: gpui::Hsla) {
    pen.rect(1.0, 10.0, width - 2.0, 1.0, color);
    pen.rect(0.0, 8.0, 1.0, 5.0, color);
    pen.rect(width - 1.0, 8.0, 1.0, 5.0, color);
}

impl Regions for Scrubber {
    type Reading = ScrubberReading;

    fn shell(&mut self) -> &mut Shell<ScrubberReading> {
        &mut self.shell
    }
}

impl RenderOnce for Scrubber {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            duration,
            step,
            disabled,
            ..
        } = self;
        let control = Control::new(&id, disabled, window, cx);
        let editing = Editing::<f64>::new(
            &id,
            self.value,
            self.on_change,
            self.on_commit,
            disabled,
            window,
            cx,
        );
        let settle = move |value| setting(value, 0.0, duration, step);
        let travel = move |key: &str, value| press(key, value, 0.0, duration, step, Curve::Linear);
        let value = expect("Scrubber", settle(editing.get(cx)));
        let length = expect("Scrubber", pixels(self.length, 24.0));
        let active = editing.is_active(cx);
        let reading = ScrubberReading {
            label: self.label,
            value,
            duration,
            step,
            fraction: value / duration,
            active,
            disabled,
        };
        let place = move |time| {
            let whole = Interval::new(0.0, duration);
            expect("Scrubber", time_pixel(time, whole, length))
        };

        // The bounds were checked above, so these only fail if a handler ran with a stale value.
        let live = {
            let editing = editing.clone();
            move |cx: &App| settle(editing.get(cx)).unwrap_or(value)
        };
        on_blur(&id, &control.focus_handle(cx), window, cx, {
            let editing = editing.clone();
            move |window, cx| editing.finish(window, cx)
        });
        let sheet = drag_sheet(&id, !disabled, window, cx, {
            let editing = editing.clone();
            let room = f64::from(length - 1.0);
            move |drag: &Drag, window: &mut Window, cx: &mut App| {
                match drag.phase {
                    Phase::Start => editing.begin(EditSource::Pointer, None, window, cx),
                    Phase::Move => {}
                    Phase::End => return editing.finish(window, cx),
                    Phase::Lost => return editing.cancel(window, cx),
                }
                // A key may have taken the gesture over.
                let ours = editing.source(cx) == Some(EditSource::Pointer);
                // Count from the middle of the first pixel.
                let fraction = ((drag.x - 0.5) / room).clamp(0.0, 1.0);
                if let Ok(next) = settle(fraction * duration)
                    && ours
                {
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
                } else if let Some(next) = travel(key, live(cx)) {
                    let busy = session.is_some_and(|session| {
                        session.cancelled || session.source == EditSource::Pointer
                    });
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
        let step_by = |by: f64| {
            let (editing, live) = (editing.clone(), live.clone());
            move |window: &mut Window, cx: &mut App| {
                if let Ok(next) = settle(live(cx) + by) {
                    editing.apply(next, EditSource::Keyboard, window, cx);
                }
            }
        };
        let (more, less) = (step_by(step), step_by(-step));

        let focused = control.focus_visible(window) && !active;
        let hovered = control.hovered() && !active;
        let at = place(value);
        let ground = drawing(length, LANE, {
            let theme = theme.clone();
            move |pen, _| {
                if hovered {
                    pen.rect(0.0, 0.0, length, LANE, theme.panel);
                }
                if focused {
                    pen.outline(0.0, 0.0, length, LANE, theme.blue);
                }
                rail(pen, length, if hovered { theme.paper } else { theme.muted });
            }
        });
        let handle = drawing(length, LANE, {
            let theme = theme.clone();
            move |pen, _| {
                Playhead::cursor(pen, at, LANE, true, &theme);
                if active {
                    pen.rect(at - 4.0, 0.0, 9.0, 3.0, theme.blue);
                    pen.rect(at, 0.0, 1.0, LANE, theme.blue);
                } else if hovered {
                    pen.rect(at - 3.0, 0.0, 7.0, 3.0, theme.paper);
                }
            }
        });

        let om = self.om;
        let buffered = match &om.buffered_range.0 {
            SuppliedKind::Given(buffered) => Some(buffered.end),
            _ => None,
        };
        let blue = theme.blue;
        let underline = move |Interval { start, end }: Interval| {
            let (start, end) = (place(start), place(end));
            drawing(length, LANE, move |pen, _| {
                pen.rect(start, 15.0, end - start, 1.0, blue);
                pen.rect(end, 14.0, 1.0, 3.0, blue);
            })
        };
        let buffer = om.buffered_range.render(&reading, underline, window, cx);
        let marks = move |markers: Vec<ScrubberMarker>| {
            let markers: Vec<_> = markers
                .into_iter()
                .filter(|marker| (0.0..=duration).contains(&marker.time))
                .map(|marker| {
                    let tone = marker.tone.unwrap_or(marker.shape.default_tone());
                    (marker.shape, place(marker.time), theme.tone(tone))
                })
                .collect();
            drawing(length, LANE, move |pen, _| {
                for (shape, x, color) in markers {
                    shape.draw(pen, x, 5.0, 10.0, color);
                }
            })
        };
        let markers = om.markers.render(&reading, marks, window, cx);
        let layer = |layer: gpui::AnyElement| div().absolute().inset_0().child(layer);
        let lane = div()
            .relative()
            .flex_none()
            .w(px(length))
            .h(px(LANE))
            .overflow_hidden()
            .child(ground)
            .children(buffer.map(layer))
            .children(markers.map(layer))
            .child(layer(handle.into_any_element()))
            .child(sheet);
        let slider = control
            .attach(lane, cx)
            .role(Role::Slider)
            .aria_label(reading.label.clone())
            .aria_value(format!(
                "{} of {} seconds",
                number::text(value),
                number::text(duration)
            ))
            .aria_numeric_value(value)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(duration)
            .aria_numeric_value_step(step);
        let slider = if disabled {
            slider
        } else {
            slider
                .on_key_down(on_key_down)
                .on_key_up(move |event, window, cx| {
                    let moves = travel(&event.keystroke.key, 0.0).is_some();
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
        };

        let text = reading.label.clone();
        let label = om.label.render_with(
            &reading,
            || Label::new(text),
            |label| label.inside(),
            window,
            cx,
        );
        let timecode = om
            .timecode
            .render(&reading, || Time::elapsed(value), window, cx);
        let scale = om.scale.render_with(
            &reading,
            || {
                Scale::new(0, duration).format(move |tick| {
                    let unit = if tick == duration { "s" } else { "" };
                    format!("{}{unit}", number::text(tick))
                })
            },
            |scale| scale.length_or(length),
            window,
            cx,
        );
        let buffered = buffered.map(|end| {
            Value::new(end)
                .treatment(Treatment::Accent)
                .captioned("BUF", Some("s".into()))
        });
        let binding = om.binding.render(&reading, |binding| binding, window, cx);

        let group = div()
            .flex()
            .flex_col()
            .flex_none()
            .items_start()
            .w(px(length))
            .gap(px(2.0))
            .child(slider)
            .children(scale);
        let core = div()
            .flex()
            .flex_wrap()
            .items_start()
            .w(px(length))
            .gap_x(px(12.0))
            .gap_y(px(6.0))
            .children(label)
            .children(timecode)
            .child(group)
            .children(buffered)
            .children(binding);
        self.shell.wrap(&reading, core, window, cx)
    }
}
