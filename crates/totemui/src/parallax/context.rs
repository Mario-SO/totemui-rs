use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, Div, ElementId, Entity, IntoElement,
    MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    Pixels, RenderOnce, StyleRefinement, Styled, Subscription, Window, canvas, div,
};

use super::{
    ParallaxHandle, ParallaxInput, ParallaxSource, clamp_unit, layer_offset, pad_unit,
    pointer_unit, tilt_unit,
};
use crate::clock::{Channel, Clock};
use crate::internal::scope::Scoped;
use crate::internal::state::key;
use crate::types::Point;

/// Moves the [`Layer`](super::Layer)s inside it.
///
/// Layers follow the pointer at the clock's motion rate, hold still while a button is down, and
/// return to rest when the pointer or the window's focus leaves. They stay at rest while the
/// platform asks for reduced motion.
///
/// ```no_run
/// # use gpui::{App, ParentElement};
/// # use totemui::{Clock, Fps, Label, Layer, ParallaxContext};
/// # fn build(cx: &mut App) -> ParallaxContext {
/// let clock = Clock::new(Fps::default(), cx);
/// ParallaxContext::new("stage", &clock)
///     .child(Layer::new(-1.0, Label::new("BEHIND")))
///     .child(Label::new("STILL"))
///     .child(Layer::new(1.0, Label::new("IN FRONT")))
/// # }
/// ```
#[derive(IntoElement)]
pub struct ParallaxContext {
    id: ElementId,
    clock: Clock,
    travel: f64,
    disabled: bool,
    input: ParallaxInput,
    base: Div,
}

impl ParallaxContext {
    /// A context whose layers follow the pointer, up to 4 pixels.
    pub fn new(id: impl Into<ElementId>, clock: &Clock) -> Self {
        Self {
            id: id.into(),
            clock: clock.clone(),
            travel: 4.0,
            disabled: false,
            input: ParallaxInput::Pointer,
            base: div().relative(),
        }
    }

    /// The furthest a layer shifts, in pixels.
    pub fn travel(mut self, travel: f64) -> Self {
        self.travel = travel;
        self
    }

    /// Keep every layer at rest.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// What moves the layers.
    pub fn input(mut self, input: ParallaxInput) -> Self {
        self.input = input;
        self
    }
}

impl Styled for ParallaxContext {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for ParallaxContext {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements);
    }
}

#[derive(Clone, PartialEq)]
struct Settings {
    clock: gpui::EntityId,
    travel: f64,
    resting: bool,
    input: ParallaxInput,
}

struct Controller {
    clock: Clock,
    settings: Settings,
    /// The stationary area the pointer is measured against. Moving layers must not feed back.
    bounds: Bounds<Pixels>,
    pointer: Option<gpui::Point<Pixels>>,
    held: bool,
    /// The position the layers were last drawn for, from -1 to 1 on each axis.
    unit: Point,
    /// The depths drawn in the last frame, to tell whether a new position moves anything.
    depths: Vec<f64>,
    ticking: Option<Subscription>,
    _activation: Subscription,
}

impl Controller {
    fn new(clock: Clock, settings: Settings, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut controller = Self {
            clock,
            settings,
            bounds: Bounds::default(),
            pointer: None,
            held: false,
            unit: Point::default(),
            depths: Vec::new(),
            ticking: None,
            _activation: cx.observe_window_activation(window, |controller, window, cx| {
                if !window.is_window_active() {
                    controller.held = false;
                    controller.leave(cx);
                }
            }),
        };
        controller.unit = controller.target();
        controller
    }

    fn configure(&mut self, clock: &Clock, settings: Settings, cx: &mut Context<Self>) {
        if self.settings == settings {
            return;
        }
        if self.settings.clock != settings.clock {
            self.clock = clock.clone();
            self.ticking = None;
        }
        self.settings = settings;
        if self.settings.input != ParallaxInput::Pointer {
            self.pointer = None;
        }
        self.sync(cx);
        if !self.held {
            self.unit = self.target();
        }
    }

    /// Where the input says the layers belong.
    fn target(&self) -> Point {
        if self.settings.resting {
            return Point::default();
        }
        match self.settings.input {
            ParallaxInput::Manual(at) => Point::new(clamp_unit(at.x), clamp_unit(at.y)),
            ParallaxInput::Pad { value, x, y } => {
                Point::new(pad_unit(value.x, x), -pad_unit(value.y, y))
            }
            ParallaxInput::Tilt { gamma, beta } => Point::new(tilt_unit(gamma), tilt_unit(beta)),
            ParallaxInput::Pointer => self.pointer.map_or(Point::default(), |at| {
                let Bounds { origin, size } = self.bounds;
                Point::new(
                    pointer_unit(at.x.to_f64(), origin.x.to_f64(), size.width.to_f64()),
                    pointer_unit(at.y.to_f64(), origin.y.to_f64(), size.height.to_f64()),
                )
            }),
        }
    }

    fn offset(&self, unit: Point, depth: f64) -> (i32, i32) {
        let travel = if self.settings.travel.is_finite() {
            self.settings.travel
        } else {
            4.0
        };
        (
            layer_offset(unit.x, travel, depth),
            layer_offset(unit.y, travel, depth),
        )
    }

    /// Move the layers, drawing again only if one of them lands on another pixel.
    fn apply(&mut self, cx: &mut Context<Self>) {
        if self.held {
            return;
        }
        let next = self.target();
        let moves = self
            .depths
            .iter()
            .any(|&depth| self.offset(next, depth) != self.offset(self.unit, depth));
        if moves {
            self.unit = next;
            cx.notify();
        }
    }

    /// Tick while the pointer drives the layers. Other inputs arrive with a render.
    fn sync(&mut self, cx: &mut Context<Self>) {
        if self.pointer.is_some() && !self.settings.resting {
            if self.ticking.is_none() {
                let controller = cx.weak_entity();
                let clock = self.clock.clone();
                self.ticking = Some(clock.subscribe(Channel::Motion, cx, move |_, cx| {
                    controller
                        .update(cx, |controller, cx| controller.apply(cx))
                        .ok();
                }));
            }
        } else {
            self.ticking = None;
            self.apply(cx);
        }
    }

    fn listens(&self) -> bool {
        self.settings.input == ParallaxInput::Pointer
    }

    fn move_to(&mut self, at: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        if self.bounds.contains(&at) || self.held {
            self.pointer = Some(at);
            self.sync(cx);
        } else {
            self.leave(cx);
        }
    }

    fn press(&mut self, at: gpui::Point<Pixels>) {
        if self.bounds.contains(&at) {
            self.held = true;
            self.pointer = Some(at);
        }
    }

    fn release(&mut self, at: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.held) {
            self.pointer = self.bounds.contains(&at).then_some(at);
            self.sync(cx);
            self.apply(cx);
        }
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        if !self.held && self.pointer.take().is_some() {
            self.sync(cx);
        }
    }
}

struct Source(Entity<Controller>);

impl ParallaxSource for Source {
    fn offset(&self, depth: f64, cx: &mut App) -> (i32, i32) {
        self.0.update(cx, |controller, _| {
            controller.depths.push(depth);
            controller.offset(controller.unit, depth)
        })
    }
}

impl RenderOnce for ParallaxContext {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let settings = Settings {
            clock: self.clock.entity().entity_id(),
            travel: self.travel,
            resting: self.disabled || cx.reduce_motion(),
            input: self.input,
        };
        let controller = window.use_keyed_state(key(&self.id, "parallax"), cx, |window, cx| {
            Controller::new(self.clock.clone(), settings.clone(), window, cx)
        });
        controller.update(cx, |controller, cx| {
            controller.configure(&self.clock, settings, cx);
            controller.depths.clear();
        });
        let handle: ParallaxHandle = Rc::new(Source(controller.clone()));
        Scoped::new(handle, self.base.child(sensor(controller)))
    }
}

/// Measures the context and listens to the pointer without getting in its way.
fn sensor(controller: Entity<Controller>) -> impl IntoElement {
    let listener = controller.clone();
    canvas(
        move |bounds, _, cx| {
            controller.update(cx, |controller, _| controller.bounds = bounds);
        },
        move |_, (), window, cx| {
            if !listener.read(cx).listens() {
                return;
            }
            // The capture phase, so that a control on an interactive layer cannot hide the event.
            window.on_mouse_event({
                let controller = listener.clone();
                move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        controller.update(cx, |it, cx| it.move_to(event.position, cx));
                    }
                }
            });
            window.on_mouse_event({
                let controller = listener.clone();
                move |event: &MouseDownEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        controller.update(cx, |it, _| it.press(event.position));
                    }
                }
            });
            window.on_mouse_event({
                let controller = listener.clone();
                move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        controller.update(cx, |it, cx| it.release(event.position, cx));
                    }
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    listener.update(cx, |it, cx| it.leave(cx));
                }
            });
        },
    )
    .absolute()
    .inset_0()
}
