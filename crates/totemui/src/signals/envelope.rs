use std::rc::Rc;

use gpui::{
    AccessibleAction, App, ElementId, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, DISABLED_OPACITY, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::gesture::Editing;
use crate::internal::number;
use crate::internal::pixels::drawing;
use crate::internal::pointer::{Drag, Phase, drag_sheet};
use crate::internal::position::{Pixel, trace};
use crate::internal::range::{FINE, expect, pixels, press};
use crate::internal::state::{Handler, key};
use crate::readouts::{Label, Treatment, Value};
use crate::theme::Theme;
use crate::types::{Curve, Edit, EditSource, Tone};

/// How a sound begins, holds and ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnvelopeShape {
    /// Seconds from silence to full level.
    pub attack: f64,
    /// Seconds from full level to the sustained one.
    pub decay: f64,
    /// The level it holds, from 0 to 1.
    pub sustain: f64,
    /// Seconds from the sustained level to silence.
    pub release: f64,
}

/// What an [`Envelope`] shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeReading {
    /// The shape.
    pub value: EnvelopeShape,
    /// The longest attack, decay or release, in seconds.
    pub span: f64,
    /// Whether a drag is changing it.
    pub active: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of an [`Envelope`]. It is filled unless told otherwise.
#[derive(Clone, Copy, Debug)]
pub struct EnvelopeOm {
    values: bool,
    fill: bool,
}

impl Default for EnvelopeOm {
    fn default() -> Self {
        Self {
            values: false,
            fill: true,
        }
    }
}

impl EnvelopeOm {
    /// The fill and nothing else.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().fill(false)
    }

    /// Write the four values below the plot.
    pub fn values(mut self, values: bool) -> Self {
        self.values = values;
        self
    }

    /// Tint the area below the line.
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }
}

/// The attack, decay, sustain and release of a sound.
///
/// A drag moves the nearest of three handles, and the middle one also sets the sustain. Shift
/// makes it ten times finer, and Escape puts the shape back. Each stage is a slider for the
/// keyboard: the arrow keys, Page Up, Page Down, Home and End move it along its travel.
///
/// ```
/// use totemui::{Envelope, EnvelopeOm, EnvelopeShape};
///
/// let shape = EnvelopeShape { attack: 0.08, decay: 0.35, sustain: 0.6, release: 0.7 };
/// let amp = Envelope::new("amp", "Amp", shape).om(EnvelopeOm::new().values(true));
/// ```
///
/// # Panics
///
/// If the span is not positive, or a size is not finite.
#[derive(IntoElement)]
pub struct Envelope {
    id: ElementId,
    label: SharedString,
    value: EnvelopeShape,
    span: f64,
    width: f32,
    height: f32,
    disabled: bool,
    on_change: Option<Handler<EnvelopeShape>>,
    on_commit: Option<Handler<Edit<EnvelopeShape>>>,
    om: EnvelopeOm,
    shell: Shell<EnvelopeReading>,
}

impl Envelope {
    /// An envelope whose stages last up to 2 seconds.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: EnvelopeShape,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value,
            span: 2.0,
            width: 200.0,
            height: 72.0,
            disabled: false,
            on_change: None,
            on_commit: None,
            om: EnvelopeOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the shape: run this with each new one, and pass it back in `value`.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&EnvelopeShape, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this once for each drag or key press that changed the shape.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<EnvelopeShape>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// The longest attack, decay or release, in seconds.
    pub fn span(mut self, span: impl Into<f64>) -> Self {
        self.span = span.into();
        self
    }

    /// The width of the plot in pixels. The default is 200.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The height of the plot in pixels. The default is 72.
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
    pub fn om(mut self, om: EnvelopeOm) -> Self {
        self.om = om;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Attack,
    Decay,
    Sustain,
    Release,
}

const STAGES: [(Stage, &str, &str); 4] = [
    (Stage::Attack, "attack", "A"),
    (Stage::Decay, "decay", "D"),
    (Stage::Sustain, "sustain", "S"),
    (Stage::Release, "release", "R"),
];

/// What a drag is holding.
#[derive(Clone, Copy)]
struct Grab {
    /// Never the sustain. The decay's handle sets that too.
    handle: Stage,
    /// Where the pointer was last.
    pointer: (f64, f64),
    /// Where the handle is along its two travels, before rounding.
    at: (f64, f64),
}

/// The plot. Handles stay whole inside its edge, each stage has a quarter of it, and the
/// sustained level holds the third.
#[derive(Clone, Copy)]
struct Plan {
    span: f64,
    width: f32,
    height: f32,
}

const EDGE: i32 = 5;

/// Where the corners of the line are.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Corners {
    attack: Pixel,
    decay: Pixel,
    /// Where the sustained level ends.
    hold: Pixel,
    release: Pixel,
}

impl Corners {
    /// The handle of a stage.
    fn handle(self, stage: Stage) -> Pixel {
        match stage {
            Stage::Attack => self.attack,
            Stage::Decay | Stage::Sustain => self.decay,
            Stage::Release => self.release,
        }
    }

    /// The handle nearest to a point. On a tie, such as a zero attack, the later one can still
    /// move away.
    fn nearest(self, x: f64, y: f64) -> Stage {
        let distance = |stage| {
            let Pixel { x: left, y: top } = self.handle(stage);
            (f64::from(left) - x).hypot(f64::from(top) - y)
        };
        [Stage::Decay, Stage::Attack]
            .into_iter()
            .fold(Stage::Release, |best, next| {
                if distance(next) < distance(best) {
                    next
                } else {
                    best
                }
            })
    }
}

impl Plan {
    fn quarter(self) -> i32 {
        (self.width as i32 - 2 * EDGE) / 4
    }

    fn drop(self) -> i32 {
        self.height as i32 - 2 * EDGE
    }

    /// How far a time is along its quarter, from 0 to 1. The travel is squared, so the short times
    /// that matter most get the most room.
    fn travel(self, time: f64) -> f64 {
        (time / self.span).clamp(0.0, 1.0).sqrt()
    }

    fn time(self, travel: f64) -> f64 {
        (travel.clamp(0.0, 1.0).powi(2) * self.span * 1000.0).round() / 1000.0
    }

    fn corners(self, shape: EnvelopeShape) -> Corners {
        let across = |time| (self.travel(time) * f64::from(self.quarter())).round() as i32;
        let floor = EDGE + self.drop();
        let level = (shape.sustain.clamp(0.0, 1.0) * f64::from(self.drop())).round() as i32;
        let attack = EDGE + across(shape.attack);
        let decay = attack + across(shape.decay);
        let hold = decay + self.width as i32 - 2 * EDGE - 3 * self.quarter();
        let y = floor - level;
        Corners {
            attack: Pixel { x: attack, y: EDGE },
            decay: Pixel { x: decay, y },
            hold: Pixel { x: hold, y },
            release: Pixel {
                x: hold + across(shape.release),
                y: floor,
            },
        }
    }

    /// Where a stage is along its travel, from 0 to 1.
    fn place(self, stage: Stage, shape: EnvelopeShape) -> f64 {
        match stage {
            Stage::Attack => self.travel(shape.attack),
            Stage::Decay => self.travel(shape.decay),
            Stage::Sustain => shape.sustain,
            Stage::Release => self.travel(shape.release),
        }
    }

    fn put(self, stage: Stage, shape: EnvelopeShape, place: f64) -> EnvelopeShape {
        let mut next = shape;
        match stage {
            Stage::Attack => next.attack = self.time(place),
            Stage::Decay => next.decay = self.time(place),
            Stage::Sustain => next.sustain = (place.clamp(0.0, 1.0) * 100.0).round() / 100.0,
            Stage::Release => next.release = self.time(place),
        }
        next
    }

    /// A stage as a percentage of its travel, so every key press moves the handle the same way.
    fn percent(self, stage: Stage, shape: EnvelopeShape) -> f64 {
        (self.place(stage, shape) * 100.0).round()
    }

    /// Where a key takes a stage, if it is one that moves it.
    fn press(self, stage: Stage, shape: EnvelopeShape, key: &str) -> Option<EnvelopeShape> {
        let percent = self.percent(stage, shape);
        let next = press(key, percent, 0.0, 100.0, 1.0, Curve::Linear)?.ok()?;
        Some(if next == percent {
            shape
        } else {
            self.put(stage, shape, next / 100.0)
        })
    }
}

fn words(stage: Stage, shape: EnvelopeShape) -> String {
    let time = match stage {
        Stage::Attack => shape.attack,
        Stage::Decay => shape.decay,
        Stage::Sustain => return format!("{}%", number::text((shape.sustain * 100.0).round())),
        Stage::Release => shape.release,
    };
    if time < 1.0 {
        format!("{} ms", number::text((time * 1000.0).round()))
    } else {
        format!("{} s", number::text((time * 100.0).round() / 100.0))
    }
}

impl Regions for Envelope {
    type Reading = EnvelopeReading;

    fn shell(&mut self) -> &mut Shell<EnvelopeReading> {
        &mut self.shell
    }
}

impl RenderOnce for Envelope {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            label,
            span,
            disabled,
            om,
            ..
        } = self;
        assert!(
            span > 0.0 && span.is_finite(),
            "Envelope: Expected a positive span"
        );
        let plan = Plan {
            span,
            width: expect("Envelope", pixels(self.width, 80.0)),
            height: expect("Envelope", pixels(self.height, 32.0)),
        };
        let editing = Editing::<EnvelopeShape, Grab>::new(
            &id,
            self.value,
            self.on_change,
            self.on_commit,
            disabled,
            window,
            cx,
        );
        editing.cancel_if_disabled(window, cx);
        let shape = editing.get(cx);
        let active = editing.is_active(cx);
        let reading = EnvelopeReading {
            value: shape,
            span,
            active,
            disabled,
        };
        let sliders = STAGES.map(|(stage, name, _)| {
            let id = key(&id, name);
            let control = Control::new(&id, disabled, window, cx);
            let focus = control.focus_handle(cx);
            (stage, name, control, focus)
        });

        let sheet = drag_sheet(&id, !disabled, window, cx, {
            let editing = editing.clone();
            let handles = sliders
                .each_ref()
                .map(|(stage, .., focus)| (*stage, focus.clone()));
            move |drag: &Drag, window: &mut Window, cx: &mut App| {
                let pointer = (drag.x, drag.y);
                match drag.phase {
                    Phase::Start => {
                        // Focus goes to the slider of the nearest handle.
                        window.prevent_default();
                        let shape = editing.get(cx);
                        let handle = plan.corners(shape).nearest(drag.x, drag.y);
                        if let Some((_, focus)) = handles.iter().find(|(stage, _)| *stage == handle)
                        {
                            window.focus(focus, cx);
                        }
                        let at = (plan.place(handle, shape), shape.sustain);
                        let grab = Grab {
                            handle,
                            pointer,
                            at,
                        };
                        editing.begin(EditSource::Pointer, Some(grab), window, cx);
                    }
                    Phase::Move => {
                        let Some(mut grab) = editing.session(cx).and_then(|session| session.drag)
                        else {
                            return;
                        };
                        let rate = if drag.fine { FINE } else { 1.0 };
                        let across = (drag.x - grab.pointer.0) / f64::from(plan.quarter());
                        let down = (drag.y - grab.pointer.1) / f64::from(plan.drop());
                        grab.at.0 += across * rate;
                        grab.at.1 -= down * rate;
                        grab.pointer = pointer;
                        editing.set_drag(grab, cx);
                        let mut next = plan.put(grab.handle, editing.get(cx), grab.at.0);
                        if grab.handle == Stage::Decay {
                            next = plan.put(Stage::Sustain, next, grab.at.1);
                        }
                        editing.set(next, window, cx);
                    }
                    Phase::End => editing.finish(window, cx),
                    Phase::Lost => editing.cancel(window, cx),
                }
            }
        });

        let over = window.use_keyed_state(key(&id, "over"), cx, |_, _| false);
        let hovered = !disabled && (active || *over.read(cx));
        let grabbed = editing.session(cx).and_then(|session| session.drag);
        let held = [Stage::Attack, Stage::Decay, Stage::Release].map(|handle| {
            let focused = |(stage, .., focus): &(Stage, _, _, gpui::FocusHandle)| {
                let own = *stage == handle || (handle, *stage) == (Stage::Decay, Stage::Sustain);
                own && !disabled && focus.is_focused(window)
            };
            let held = grabbed.is_some_and(|grab| grab.handle == handle);
            (handle, held || sliders.iter().any(focused))
        });
        let focused = sliders
            .iter()
            .any(|(.., control, _)| control.focus_visible(window));
        let corners = plan.corners(shape);
        let face = drawing(plan.width, plan.height, {
            let theme = theme.clone();
            move |pen, _| {
                let floor = EDGE + plan.drop();
                let start = Pixel { x: EDGE, y: floor };
                let Corners {
                    attack,
                    decay,
                    hold,
                    release,
                } = corners;
                let mut line = Vec::new();
                trace(&[start, attack, decay, hold, release], |pixel, _| {
                    line.push(pixel);
                });

                pen.rect(0.0, 0.0, plan.width, plan.height, theme.ink);
                if om.fill {
                    for x in EDGE..=release.x {
                        let column = line.iter().filter(|pixel| pixel.x == x);
                        let top = column.map(|pixel| pixel.y).min().unwrap_or(floor);
                        let height = (floor - top) as f32;
                        pen.rect(x as f32, top as f32, 1.0, height, theme.blue.opacity(0.16));
                    }
                }
                for Pixel { x, y } in [attack, decay, hold] {
                    for y in (y..floor).step_by(3) {
                        pen.rect(x as f32, y as f32, 1.0, 1.0, theme.line);
                    }
                }
                for Pixel { x, y } in line {
                    pen.rect(x as f32, y as f32, 1.0, 1.0, theme.blue);
                }
                for (handle, held) in held {
                    let Pixel { x, y } = corners.handle(handle);
                    let (left, top) = (x as f32 - 3.0, y as f32 - 3.0);
                    let fill = if held { theme.pink } else { theme.ink };
                    let border = if hovered { theme.paper } else { theme.pink };
                    pen.rect(left, top, 7.0, 7.0, fill);
                    pen.outline(left, top, 7.0, 7.0, border);
                }
                let edge = if focused { theme.pink } else { theme.line };
                pen.outline(0.0, 0.0, plan.width, plan.height, edge);
            }
        });

        // The sliders carry the keyboard and the names. The pointer belongs to the plot.
        let sliders = sliders.map(|(stage, name, control, _)| {
            let Pixel { x, y } = corners.handle(stage);
            let slider = div()
                .absolute()
                .left(px(x as f32 - 5.0))
                .top(px(y as f32 - 5.0))
                .size(px(11.0));
            let slider = if disabled {
                // The whole envelope is dimmed at once.
                slider.id(key(&id, name))
            } else {
                control.attach(slider, cx)
            };
            let slide = |key: &'static str| {
                let editing = editing.clone();
                move |window: &mut Window, cx: &mut App| {
                    if let Some(next) = plan.press(stage, editing.get(cx), key) {
                        editing.apply(next, EditSource::Keyboard, window, cx);
                    }
                }
            };
            let (more, less) = (slide("right"), slide("left"));
            let editing = editing.clone();
            slider
                .role(Role::Slider)
                .aria_label(format!("{label} {name}"))
                .aria_value(words(stage, shape))
                .aria_numeric_value(plan.percent(stage, shape))
                .aria_min_numeric_value(0.0)
                .aria_max_numeric_value(100.0)
                .aria_numeric_value_step(1.0)
                .when(!disabled, |slider| {
                    slider
                        .on_key_down(move |event: &KeyDownEvent, window, cx| {
                            let key = event.keystroke.key.as_str();
                            if key == "escape" && editing.source(cx).is_some() {
                                editing.cancel(window, cx);
                            } else if let Some(next) = plan.press(stage, editing.get(cx), key)
                                && is_plain(event)
                            {
                                if editing.source(cx).is_none() {
                                    editing.apply(next, EditSource::Keyboard, window, cx);
                                }
                            } else {
                                return;
                            }
                            cx.stop_propagation();
                        })
                        .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                            more(window, cx);
                        })
                        .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                            less(window, cx);
                        })
                })
        });

        let plot = div()
            .id(key(&id, "plot"))
            .relative()
            .flex_none()
            .w(px(plan.width))
            .h(px(plan.height))
            .on_hover(move |on, _, cx| {
                over.update(cx, |over, cx| {
                    *over = *on;
                    cx.notify();
                });
            })
            .child(face)
            .children(sliders)
            .child(sheet);
        let values = om.values.then(|| {
            div()
                .flex()
                .justify_between()
                .gap(px(6.0))
                .children(STAGES.map(|(stage, _, letter)| {
                    let words = words(stage, shape).to_uppercase();
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(Label::new(letter).tone(Tone::Muted))
                        .child(Value::new(words).treatment(Treatment::Plain))
                }))
        });
        let core = div()
            .id(id)
            .role(Role::Group)
            .aria_label(label)
            .flex()
            .flex_col()
            .gap(px(4.0))
            .when(disabled, |envelope| envelope.opacity(DISABLED_OPACITY))
            .child(plot)
            .children(values);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN: Plan = Plan {
        span: 2.0,
        width: 210.0,
        height: 90.0,
    };

    const SHAPE: EnvelopeShape = EnvelopeShape {
        attack: 0.5,
        decay: 0.5,
        sustain: 0.5,
        release: 0.5,
    };

    #[test]
    fn half_the_travel_is_a_quarter_of_the_span() {
        assert_eq!(PLAN.travel(0.5), 0.5);
        assert_eq!(PLAN.time(0.5), 0.5);
        assert_eq!(PLAN.time(2.0), 2.0);
        let corners = PLAN.corners(SHAPE);
        assert_eq!(corners.attack, Pixel { x: 30, y: 5 });
        assert_eq!(corners.decay, Pixel { x: 55, y: 45 });
        assert_eq!(corners.hold, Pixel { x: 105, y: 45 });
        assert_eq!(corners.release, Pixel { x: 130, y: 85 });
    }

    #[test]
    fn a_press_picks_the_nearest_handle_and_the_later_of_two() {
        let nearest = |shape, x, y| PLAN.corners(shape).nearest(x, y);
        assert_eq!(nearest(SHAPE, 32.0, 9.0), Stage::Attack);
        assert_eq!(nearest(SHAPE, 60.0, 50.0), Stage::Decay);
        let flat = EnvelopeShape {
            sustain: 1.0,
            ..EnvelopeShape::default()
        };
        assert_eq!(nearest(flat, 5.0, 5.0), Stage::Decay);
    }

    #[test]
    fn times_and_levels_have_units() {
        let shape = EnvelopeShape {
            attack: 1.234,
            ..SHAPE
        };
        assert_eq!(words(Stage::Attack, shape), "1.23 s");
        assert_eq!(words(Stage::Decay, shape), "500 ms");
        assert_eq!(words(Stage::Sustain, shape), "50%");
    }
}
